//! The clipboard of the session: it notes what is copied (clips.rs), keeps
//! it when the app it came from closes, and answers on D-Bus under Klipper's
//! name and calls, so Win+V and Raye Settings work the same on Plasma and
//! here. What is picked in Win+V or Win+. goes on to the window that has the
//! keys. One thread, asleep until something is copied or asked.

use crate::clips::{Clips, Settings};
use crate::keys;
use async_io::{Async, Timer};
use futures_lite::{future, AsyncReadExt};
use std::collections::{HashMap, VecDeque};
use std::fs::File;
use std::io::{PipeReader, Write};
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::{wl_registry, wl_seat::WlSeat};
use wayland_client::{event_created_child, Connection, Dispatch, EventQueue, Proxy, QueueHandle};
use wayland_protocols::ext::data_control::v1::client::{
    ext_data_control_device_v1::{self as ext_device, ExtDataControlDeviceV1 as ExtDevice},
    ext_data_control_manager_v1::ExtDataControlManagerV1 as ExtManager,
    ext_data_control_offer_v1::{self as ext_offer, ExtDataControlOfferV1 as ExtOffer},
    ext_data_control_source_v1::{self as ext_source, ExtDataControlSourceV1 as ExtSource},
};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1 as KeyboardManager, zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1 as Keyboard,
};
use wayland_protocols_wlr::data_control::v1::client::{
    zwlr_data_control_device_v1::{self as wlr_device, ZwlrDataControlDeviceV1 as WlrDevice},
    zwlr_data_control_manager_v1::ZwlrDataControlManagerV1 as WlrManager,
    zwlr_data_control_offer_v1::{self as wlr_offer, ZwlrDataControlOfferV1 as WlrOffer},
    zwlr_data_control_source_v1::{self as wlr_source, ZwlrDataControlSourceV1 as WlrSource},
};
use zbus::message::Header;
use zbus::object_server::SignalEmitter;

const NAME: &str = "org.kde.klipper";
const PATH: &str = "/klipper";
/// Win+V and Win+.: its name, and the only program we press keys for under it.
const PANEL: &str = "org.raye.InputPanel";
const PANEL_PROGRAM: &str = "/usr/bin/raye-inputpanel";

/// On what we put there ourselves, to know it again.
const OURS: &str = "application/x-raye-clipboard";
/// The compositor keeps what an app copied meanwhile instead of this.
const ONLY_IF_EMPTY: &str = "application/x-kde-onlyReplaceEmpty";
/// A password manager says that this must not be remembered.
const SECRET: &str = "x-kde-passwordManagerHint";
const TEXTS: [&str; 5] = ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain", "STRING", "TEXT"];
/// Kept for when the app is gone, besides the text.
const RICH: [&str; 5] = [
    "text/html",
    "text/uri-list",
    "application/x-kde-cutselection",
    "x-special/gnome-copied-files",
    "image/png",
];

/// After an emoji the clipboard gets back what it had, once the app has read it.
const READ_BY_THEN: Duration = Duration::from_millis(600);
/// What the panel puts back comes at once; on a busy PC, item by item.
const AT_ONCE: Duration = Duration::from_millis(500);
const REFILLED_BY_THEN: Duration = Duration::from_secs(5);
/// An app that does not hand over what was copied in this time is left alone.
const PATIENCE: Duration = Duration::from_secs(3);
/// One format of one copy; more is not kept.
const LARGEST: usize = 32 * 1024 * 1024;

type Formats = HashMap<String, Arc<Vec<u8>>>;

#[derive(Debug)]
enum Do {
    Copy(String),
    /// Copy, press the keys, and put back what was there before if so asked.
    Paste { text: String, back: bool },
    Empty,
}

struct Inner {
    clips: Clips,
    current: String,
    /// The panel looked at the clipboard: it does so before an emoji only.
    looked: bool,
    refill: Option<Refill>,
}

/// The panel cannot delete one item: it empties the history and copies the
/// others again, the oldest first. None of those is a pick, and pasting them
/// would type the whole history into the user's window.
struct Refill {
    last: Instant,
    /// what may still come, in its order
    left: VecDeque<String>,
}

impl Refill {
    fn new(history: &[String], now: Instant) -> Refill {
        Refill { last: now, left: history.iter().rev().cloned().collect() }
    }

    /// True when this one belongs to it.
    fn takes(&mut self, text: &str, now: Instant) -> bool {
        let since = now.saturating_duration_since(self.last);
        let at = self.left.iter().position(|t| t == text).filter(|_| since < REFILLED_BY_THEN);
        if at.is_none() && since >= AT_ONCE {
            return false;
        }
        self.left.drain(..at.map_or(0, |at| at + 1));
        self.last = now;
        true
    }
}
type Shared = Arc<Mutex<Inner>>;

impl Inner {
    /// Copied by an app. True when the history changed.
    fn note(&mut self, text: String, secret: bool) -> bool {
        if secret {
            self.current.clear();
            return false;
        }
        let changed = self.clips.add(&text);
        self.current = text;
        changed
    }
}

/// The mark alone is enough: its app may be too slow to say what it means.
fn is_secret(formats: &[String]) -> bool {
    formats.iter().any(|f| f == SECRET)
}

fn lock(shared: &Shared) -> MutexGuard<'_, Inner> {
    shared.lock().unwrap_or_else(|e| e.into_inner())
}

/// Where the settings and the history are.
#[derive(Clone)]
pub struct Places {
    /// the system's first, the user's last
    pub settings: Vec<PathBuf>,
    pub history: PathBuf,
}

impl Places {
    fn read(&self) -> Settings {
        Settings::read(&self.settings.iter().filter_map(|f| std::fs::read_to_string(f).ok()).collect::<Vec<_>>())
    }
}

/// Says which app has the keys.
pub type Front = Box<dyn Fn() -> String + Send>;

/// Starts the thread; what goes wrong is said on stderr, and the clipboard
/// then works without a history.
pub fn open(places: Places, front: Front) {
    let run = move || {
        if let Err(e) = future::block_on(run(places, front)) {
            eprintln!("raye-desktop: no clipboard history: {e}");
        }
    };
    if let Err(e) = std::thread::Builder::new().name("clipboard".into()).stack_size(512 * 1024).spawn(run) {
        eprintln!("raye-desktop: no clipboard history: {e}");
    }
}

// --- D-Bus -------------------------------------------------------------------

struct Service {
    shared: Shared,
    places: Places,
    asks: async_channel::Sender<Do>,
    /// The program picks come from; none when labwc does not let us press keys.
    panel: Option<PathBuf>,
}

fn runs(pid: u32, program: &Path) -> bool {
    std::fs::read_link(format!("/proc/{pid}/exe")).is_ok_and(|exe| {
        // updated while it runs
        exe == *program || exe.to_str().and_then(|e| e.strip_suffix(" (deleted)")).is_some_and(|e| program == Path::new(e))
    })
}

impl Service {
    /// The panel, and not another program that uses Klipper's calls or took
    /// the panel's name while it is not running.
    async fn is_panel(&self, header: &Header<'_>, bus: &zbus::Connection) -> bool {
        let (Some(program), Some(sender), Ok(name)) = (&self.panel, header.sender(), PANEL.try_into()) else { return false };
        let Ok(dbus) = zbus::fdo::DBusProxy::new(bus).await else { return false };
        if !dbus.get_name_owner(name).await.is_ok_and(|owner| *owner == *sender) {
            return false;
        }
        let Ok(pid) = dbus.get_connection_unix_process_id(sender.clone().into()).await else { return false };
        runs(pid, program)
    }
}

#[zbus::interface(name = "org.kde.klipper.klipper")]
impl Service {
    #[zbus(name = "getClipboardContents")]
    async fn contents(&self, #[zbus(header)] header: Header<'_>, #[zbus(connection)] bus: &zbus::Connection) -> String {
        let panel = self.is_panel(&header, bus).await;
        let mut inner = lock(&self.shared);
        inner.looked |= panel;
        inner.current.clone()
    }

    #[zbus(name = "setClipboardContents")]
    async fn set_contents(
        &self,
        text: String,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] bus: &zbus::Connection,
        #[zbus(signal_emitter)] to: SignalEmitter<'_>,
    ) {
        if text.is_empty() {
            return;
        }
        let panel = self.is_panel(&header, bus).await;
        let (changed, pick, back) = {
            let mut inner = lock(&self.shared);
            // it looks before an emoji, never while it puts the others back
            let refilled = panel && !inner.looked && inner.refill.as_mut().is_some_and(|r| r.takes(&text, Instant::now()));
            let pick = panel && !refilled;
            if pick {
                inner.refill = None;
            }
            let back = pick && std::mem::take(&mut inner.looked);
            inner.current = text.clone();
            // an emoji only passes through
            (!back && inner.clips.add(&text), pick, back)
        };
        let _ = self.asks.try_send(if pick { Do::Paste { text, back } } else { Do::Copy(text) });
        if changed {
            let _ = Service::updated(&to).await;
        }
    }

    #[zbus(name = "clearClipboardContents")]
    fn clear_contents(&self) {
        lock(&self.shared).current.clear();
        let _ = self.asks.try_send(Do::Empty);
    }

    #[zbus(name = "clearClipboardHistory")]
    async fn clear_history(
        &self,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] bus: &zbus::Connection,
        #[zbus(signal_emitter)] to: SignalEmitter<'_>,
    ) {
        let panel = self.is_panel(&header, bus).await;
        {
            let mut inner = lock(&self.shared);
            inner.refill = panel.then(|| Refill::new(inner.clips.texts(), Instant::now()));
            inner.looked = false;
            inner.clips.clear();
        }
        let _ = Service::updated(&to).await;
    }

    /// It is saved with every change.
    #[zbus(name = "saveClipboardHistory")]
    fn save_history(&self) {}

    #[zbus(name = "getClipboardHistoryMenu")]
    fn history(&self) -> Vec<String> {
        lock(&self.shared).clips.texts().to_vec()
    }

    #[zbus(name = "getClipboardHistoryItem")]
    fn history_item(&self, at: i32) -> String {
        usize::try_from(at).ok().and_then(|at| lock(&self.shared).clips.texts().get(at).cloned()).unwrap_or_default()
    }

    #[zbus(name = "reloadConfig")]
    async fn reload(&self, #[zbus(signal_emitter)] to: SignalEmitter<'_>) {
        let settings = self.places.read();
        let shorter = lock(&self.shared).clips.set(settings);
        if shorter {
            let _ = Service::updated(&to).await;
        }
    }

    #[zbus(signal, name = "clipboardHistoryUpdated")]
    async fn updated(to: &SignalEmitter<'_>) -> zbus::Result<()>;
}

async fn serve(address: Option<&str>, service: Service) -> zbus::Result<zbus::Connection> {
    let builder = match address {
        Some(address) => zbus::connection::Builder::address(address)?,
        None => zbus::connection::Builder::session()?,
    };
    // our own thread turns the connection: none of zbus's
    builder.internal_executor(false).serve_at(PATH, service)?.build().await
}

// --- Wayland -----------------------------------------------------------------

enum Manager {
    Ext(ExtManager),
    Wlr(WlrManager),
}

enum Device {
    Ext(ExtDevice),
    Wlr(WlrDevice),
}

#[derive(Clone, PartialEq)]
enum Offer {
    Ext(ExtOffer),
    Wlr(WlrOffer),
}

#[derive(Clone, PartialEq)]
enum Source {
    Ext(ExtSource),
    Wlr(WlrSource),
}

impl Manager {
    fn get_data_device(&self, seat: &WlSeat, qh: &QueueHandle<State>) -> Device {
        match self {
            Manager::Ext(m) => Device::Ext(m.get_data_device(seat, qh, ())),
            Manager::Wlr(m) => Device::Wlr(m.get_data_device(seat, qh, ())),
        }
    }
    fn create_data_source(&self, qh: &QueueHandle<State>) -> Source {
        match self {
            Manager::Ext(m) => Source::Ext(m.create_data_source(qh, ())),
            Manager::Wlr(m) => Source::Wlr(m.create_data_source(qh, ())),
        }
    }
}

impl Device {
    fn set_selection(&self, source: Option<&Source>) {
        match (self, source) {
            (Device::Ext(d), Some(Source::Ext(s))) => d.set_selection(Some(s)),
            (Device::Ext(d), None) => d.set_selection(None),
            (Device::Wlr(d), Some(Source::Wlr(s))) => d.set_selection(Some(s)),
            (Device::Wlr(d), None) => d.set_selection(None),
            _ => {}
        }
    }
}

impl Offer {
    fn receive(&self, mime_type: String, fd: std::os::fd::BorrowedFd<'_>) {
        match self {
            Offer::Ext(o) => o.receive(mime_type, fd),
            Offer::Wlr(o) => o.receive(mime_type, fd),
        }
    }
    fn destroy(&self) {
        match self {
            Offer::Ext(o) => o.destroy(),
            Offer::Wlr(o) => o.destroy(),
        }
    }
}

impl Source {
    fn offer(&self, mime_type: String) {
        match self {
            Source::Ext(s) => s.offer(mime_type),
            Source::Wlr(s) => s.offer(mime_type),
        }
    }
    fn destroy(&self) {
        match self {
            Source::Ext(s) => s.destroy(),
            Source::Wlr(s) => s.destroy(),
        }
    }
}

/// What an app copied, before it is read.
#[derive(Default)]
struct Offered {
    offer: Option<Offer>,
    formats: Vec<String>,
}

#[derive(Default)]
struct State {
    /// offers said, not yet used
    coming: HashMap<wayland_client::backend::ObjectId, Vec<String>>,
    /// the clipboard changed: to this, or to nothing
    news: Option<Offered>,
    /// what we put on the clipboard
    given: Option<(Source, Arc<Formats>)>,
    ended: bool,
}

struct Clipboard {
    connection: Connection,
    manager: Manager,
    device: Device,
    handle: QueueHandle<State>,
    state: State,
    shared: Shared,
    /// the last copy, for when its app closes; none for a secret
    held: Option<Arc<Formats>>,
    seat: WlSeat,
    keyboards: Option<KeyboardManager>,
    front: Front,
    /// what goes back on the clipboard, and when
    before: Option<(Instant, Arc<Formats>)>,
}

async fn run(places: Places, front: Front) -> Result<(), String> {
    let connection = Connection::connect_to_env().map_err(|e| format!("no Wayland session: {e}"))?;
    let (globals, queue) = registry_queue_init::<State>(&connection).map_err(|e| e.to_string())?;
    let handle = queue.handle();
    let manager = if let Ok(ext) = globals.bind::<ExtManager, _, _>(&handle, 1..=1, ()) {
        Manager::Ext(ext)
    } else if let Ok(wlr) = globals.bind::<WlrManager, _, _>(&handle, 1..=2, ()) {
        Manager::Wlr(wlr)
    } else {
        return Err("compositor exposes neither ext_data_control_manager_v1 nor zwlr_data_control_manager_v1".into());
    };
    let seat: WlSeat = globals.bind(&handle, 1..=9, ()).map_err(|e| e.to_string())?;
    let device = manager.get_data_device(&seat, &handle);
    let keyboards: Option<KeyboardManager> = globals.bind(&handle, 1..=1, ()).ok();

    let shared = Arc::new(Mutex::new(Inner { clips: Clips::open(&places.history, places.read()), current: String::new(), looked: false, refill: None }));
    let (asks, asked) = async_channel::unbounded();
    let said = |e: zbus::Error| e.to_string();
    let bus = serve(None, Service { shared: shared.clone(), places, asks, panel: keyboards.is_some().then(|| PANEL_PROGRAM.into()) }).await.map_err(said)?;
    let clipboard = Clipboard { connection, manager, device, handle, state: State::default(), shared, held: None, seat, keyboards, front, before: None };
    let turning = bus.executor().clone();
    let work = async {
        // plasmashell has it when it took over from us
        bus.request_name_with_flags(NAME, zbus::fdo::RequestNameFlags::DoNotQueue.into()).await.map_err(said)?;
        clipboard.listen(queue, asked, &bus).await
    };
    future::or(work, async {
        loop {
            turning.tick().await;
        }
    })
    .await
}

impl Clipboard {
    async fn listen(mut self, mut queue: EventQueue<State>, asked: async_channel::Receiver<Do>, bus: &zbus::Connection) -> Result<(), String> {
        let connection = self.connection.clone();
        let backend = connection.backend();
        let socket = Async::new(backend.poll_fd()).map_err(|e| e.to_string())?;
        let to = SignalEmitter::new(bus, PATH).map_err(|e| e.to_string())?;
        loop {
            queue.dispatch_pending(&mut self.state).map_err(|e| e.to_string())?;
            if self.state.ended {
                return Err("compositor ended clipboard control".into());
            }
            if let Some(news) = self.state.news.take() {
                if self.copied(news).await {
                    let _ = Service::updated(&to).await;
                }
                continue;
            }
            let _ = queue.flush();
            let Some(guard) = queue.prepare_read() else { continue };
            let due = self.before.as_ref().map(|(when, _)| *when);
            let ask = future::or(async { asked.recv().await.ok() }, async {
                let news = async {
                    let _ = socket.readable().await;
                };
                match due {
                    Some(when) => future::or(news, async { Timer::at(when).await; }).await,
                    None => news.await,
                }
                None
            });
            match ask.await {
                Some(Do::Copy(text)) => {
                    self.before = None;
                    self.give(with_text(text));
                }
                Some(Do::Paste { text, back }) => self.paste(text, back),
                Some(Do::Empty) => {
                    self.held = None;
                    self.before = None;
                    self.device.set_selection(None);
                }
                None => {
                    if let Err(e) = guard.read() {
                        // woken for nothing is no fault
                        if !matches!(&e, wayland_client::backend::WaylandError::Io(e) if e.kind() == std::io::ErrorKind::WouldBlock) {
                            return Err(format!("the link to the compositor ended: {e}"));
                        }
                    }
                }
            }
            self.put_back();
        }
    }

    fn paste(&mut self, text: String, back: bool) {
        // of two emoji in a row the first one is not what was there before
        let before = self.before.take().map(|(_, formats)| formats).or_else(|| self.held.clone());
        self.before = before.filter(|_| back).map(|formats| (Instant::now() + READ_BY_THEN, formats));
        self.give(with_text(text));
        let Some(manager) = &self.keyboards else { return };
        if let Err(e) = keys::paste(manager, &self.seat, &self.handle, keys::is_terminal(&(self.front)())) {
            eprintln!("raye-desktop: what was picked is on the clipboard but could not be pasted: {e}");
        }
    }

    fn put_back(&mut self) {
        let Some((_, formats)) = self.before.take_if(|(when, _)| *when <= Instant::now()) else { return };
        let mut formats = (*formats).clone();
        formats.remove(ONLY_IF_EMPTY);
        let text = formats.get(TEXTS[0]).map(|t| String::from_utf8_lossy(t).into_owned()).unwrap_or_default();
        lock(&self.shared).current = text;
        self.give(formats);
    }

    /// The clipboard changed. True when the history did.
    async fn copied(&mut self, news: Offered) -> bool {
        let Some(offer) = news.offer else {
            // its app closed, or emptied it
            let hold = lock(&self.shared).clips.settings().hold;
            match self.held.clone().filter(|_| hold) {
                Some(formats) => {
                    let mut formats = (*formats).clone();
                    formats.insert(ONLY_IF_EMPTY.into(), Arc::new(b"1".to_vec()));
                    self.give(formats);
                }
                None => {
                    self.held = None;
                    lock(&self.shared).current.clear();
                }
            }
            return false;
        };
        if news.formats.iter().any(|f| f == OURS) {
            offer.destroy();
            return false;
        }
        self.before = None; // the user copied something meanwhile
        let formats = self.read(&offer, &news.formats).await;
        offer.destroy();
        let text = formats.get(TEXTS[0]).map(|t| String::from_utf8_lossy(t).replace('\0', "")).unwrap_or_default();
        let secret = is_secret(&news.formats);
        self.held = (!secret && !formats.is_empty()).then(|| Arc::new(formats));
        lock(&self.shared).note(text, secret)
    }

    async fn read(&self, offer: &Offer, offered: &[String]) -> Formats {
        let mut out = Formats::new();
        let has = |f: &str| offered.iter().any(|o| o == f);
        if is_secret(offered) {
            return out; // not even read
        }
        if let Some(format) = TEXTS.into_iter().find(|f| has(f)) {
            if let Some(bytes) = self.receive(offer, format).await {
                out.extend(with_text(String::from_utf8_lossy(&bytes).into_owned()));
            }
        }
        for format in RICH.into_iter().filter(|f| has(f)) {
            // the picture of a text (a table cell) is not worth its memory
            if format == "image/png" && out.contains_key(TEXTS[0]) {
                continue;
            }
            if let Some(bytes) = self.receive(offer, format).await {
                out.insert(format.into(), Arc::new(bytes));
            }
        }
        out
    }

    /// None when the app takes too long, or when it is too much.
    async fn receive(&self, offer: &Offer, format: &str) -> Option<Vec<u8>> {
        let (from, into) = std::io::pipe().ok()?;
        offer.receive(format.into(), std::os::fd::AsFd::as_fd(&into));
        self.connection.flush().ok()?;
        drop(into);
        read_pipe(from).await
    }

    /// Puts it on the clipboard, as our own.
    fn give(&mut self, formats: Formats) {
        let formats = Arc::new(formats);
        let source = self.manager.create_data_source(&self.handle);
        for format in formats.keys() {
            source.offer(format.clone());
        }
        source.offer(OURS.into());
        self.device.set_selection(Some(&source));
        if let Some((old, _)) = self.state.given.replace((source, formats.clone())) {
            old.destroy();
        }
        self.held = Some(formats);
    }
}

fn with_text(text: String) -> Formats {
    let bytes = Arc::new(text.into_bytes());
    TEXTS.iter().take(3).map(|f| (f.to_string(), bytes.clone())).collect()
}

async fn read_pipe(from: PipeReader) -> Option<Vec<u8>> {
    let read = async {
        let mut out = Vec::new();
        let mut from = Async::new(from).ok()?.take(LARGEST as u64 + 1);
        from.read_to_end(&mut out).await.ok()?;
        (out.len() <= LARGEST).then_some(out)
    };
    future::or(read, async {
        Timer::after(PATIENCE).await;
        None
    })
    .await
}

/// An app may read slowly, or go away halfway: a thread of its own, on which
/// a closed pipe is an error and not the end of the shell.
fn send(bytes: Arc<Vec<u8>>, to: OwnedFd) {
    let write = move || {
        // SAFETY: a signal set on the stack, for this thread only
        unsafe {
            let mut set = std::mem::zeroed();
            libc::sigemptyset(&mut set);
            libc::sigaddset(&mut set, libc::SIGPIPE);
            libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
        }
        let _ = File::from(to).write_all(&bytes);
    };
    let _ = std::thread::Builder::new().name("paste".into()).stack_size(64 * 1024).spawn(write);
}

impl Dispatch<ExtDevice, ()> for State {
    fn event(state: &mut Self, _: &ExtDevice, event: ext_device::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            ext_device::Event::DataOffer { id } => {
                state.coming.insert(id.id(), Vec::new());
            }
            ext_device::Event::Selection { id } => {
                let formats = id.as_ref().and_then(|o| state.coming.remove(&o.id())).unwrap_or_default();
                if let Some(old) = state.news.replace(Offered { offer: id.map(Offer::Ext), formats }).and_then(|n| n.offer) {
                    old.destroy();
                }
            }
            // what the middle button pastes is not ours to keep
            ext_device::Event::PrimarySelection { id: Some(offer) } => {
                state.coming.remove(&offer.id());
                offer.destroy();
            }
            ext_device::Event::Finished => state.ended = true,
            _ => {}
        }
    }
    event_created_child!(State, ExtDevice, [ext_device::EVT_DATA_OFFER_OPCODE => (ExtOffer, ())]);
}

impl Dispatch<ExtOffer, ()> for State {
    fn event(state: &mut Self, offer: &ExtOffer, event: ext_offer::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let ext_offer::Event::Offer { mime_type } = event {
            state.coming.entry(offer.id()).or_default().push(mime_type);
        }
    }
}

impl Dispatch<ExtSource, ()> for State {
    fn event(state: &mut Self, source: &ExtSource, event: ext_source::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            ext_source::Event::Send { mime_type, fd } => {
                if let Some(bytes) = state.given.as_ref().filter(|(s, _)| matches!(s, Source::Ext(es) if es == source)).and_then(|(_, f)| f.get(&mime_type)) {
                    send(bytes.clone(), fd);
                }
            }
            ext_source::Event::Cancelled
                if state.given.as_ref().is_some_and(|(s, _)| matches!(s, Source::Ext(es) if es == source)) =>
            {
                state.given = None;
                source.destroy();
            }
            _ => {}
        }
    }
}

impl Dispatch<WlrDevice, ()> for State {
    fn event(state: &mut Self, _: &WlrDevice, event: wlr_device::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            wlr_device::Event::DataOffer { id } => {
                state.coming.insert(id.id(), Vec::new());
            }
            wlr_device::Event::Selection { id } => {
                let formats = id.as_ref().and_then(|o| state.coming.remove(&o.id())).unwrap_or_default();
                if let Some(old) = state.news.replace(Offered { offer: id.map(Offer::Wlr), formats }).and_then(|n| n.offer) {
                    old.destroy();
                }
            }
            wlr_device::Event::PrimarySelection { id: Some(offer) } => {
                state.coming.remove(&offer.id());
                offer.destroy();
            }
            wlr_device::Event::Finished => state.ended = true,
            _ => {}
        }
    }
    event_created_child!(State, WlrDevice, [wlr_device::EVT_DATA_OFFER_OPCODE => (WlrOffer, ())]);
}

impl Dispatch<WlrOffer, ()> for State {
    fn event(state: &mut Self, offer: &WlrOffer, event: wlr_offer::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wlr_offer::Event::Offer { mime_type } = event {
            state.coming.entry(offer.id()).or_default().push(mime_type);
        }
    }
}

impl Dispatch<WlrSource, ()> for State {
    fn event(state: &mut Self, source: &WlrSource, event: wlr_source::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            wlr_source::Event::Send { mime_type, fd } => {
                if let Some(bytes) = state.given.as_ref().filter(|(s, _)| matches!(s, Source::Wlr(ws) if ws == source)).and_then(|(_, f)| f.get(&mime_type)) {
                    send(bytes.clone(), fd);
                }
            }
            wlr_source::Event::Cancelled
                if state.given.as_ref().is_some_and(|(s, _)| matches!(s, Source::Wlr(ws) if ws == source)) =>
            {
                state.given = None;
                source.destroy();
            }
            _ => {}
        }
    }
}

macro_rules! silent {
    ($($what:ty => $data:ty),*) => {$(
        impl Dispatch<$what, $data> for State {
            fn event(_: &mut Self, _: &$what, _: <$what as Proxy>::Event, _: &$data, _: &Connection, _: &QueueHandle<Self>) {}
        }
    )*};
}
silent!(KeyboardManager => (), Keyboard => (), ExtManager => (), WlrManager => (), WlSeat => (), wl_registry::WlRegistry => GlobalListContents);

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};

    #[test]
    fn a_pipe_is_read_to_its_end() {
        let (from, mut into) = std::io::pipe().unwrap();
        std::thread::spawn(move || into.write_all(&[7; 200_000]).unwrap());
        assert_eq!(future::block_on(read_pipe(from)).map(|b| b.len()), Some(200_000));
    }

    #[test]
    fn an_app_that_closes_early_does_no_harm() {
        let (from, into) = std::io::pipe().unwrap();
        drop(from);
        send(Arc::new(vec![1; 1_000_000]), into.into());
        std::thread::sleep(Duration::from_millis(200));
    }

    #[test]
    fn a_password_never_enters_the_history_nor_its_file() {
        let dir = std::env::temp_dir().join(format!("raye-secret-{}", std::process::id()));
        let file = dir.join("clipboard.json");
        let mut inner = Inner { clips: Clips::open(&file, Settings::default()), current: String::new(), looked: false, refill: None };
        let offer = |f: &[&str]| f.iter().map(|f| f.to_string()).collect::<Vec<_>>();
        assert!(inner.note("plain".into(), is_secret(&offer(&["text/plain"]))));
        assert!(!inner.note("hunter2".into(), is_secret(&offer(&["text/plain", "x-kde-passwordManagerHint"]))));
        assert_eq!((inner.clips.texts(), inner.current.as_str()), (&["plain".to_owned()][..], ""));
        assert!(!std::fs::read_to_string(&file).unwrap().contains("hunter2"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_name_alone_does_not_make_a_program_the_panel() {
        let me = std::process::id();
        assert!(runs(me, &std::env::current_exe().unwrap()));
        assert!(!runs(me, Path::new(PANEL_PROGRAM)));
    }

    #[test]
    fn what_the_panel_puts_back_is_no_pick_even_on_a_slow_pc() {
        let history = ["new", "middle", "old"].map(str::to_owned);
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        // "middle" deleted, seconds between the others
        let mut refill = Refill::new(&history, start);
        assert!(refill.takes("old", at(3000)) && refill.takes("new", at(6000)));
        // all are back: the next one is picked
        assert!(refill.takes("old", at(6100)));
        assert!(!refill.takes("old", at(6700)));
        // the newest deleted, or all of them: not in the way for long
        let mut refill = Refill::new(&history, start);
        assert!(!refill.takes("emoji", at(600)) && !refill.takes("new", at(5100)));
    }

    /// As Raye Settings and Win+V ask it.
    #[test]
    fn the_history_answers_under_klipper_s_name() {
        let mut daemon = Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--print-address"])
            .stdout(Stdio::piped())
            .spawn()
            .expect("dbus-daemon");
        let mut address = String::new();
        BufReader::new(daemon.stdout.take().unwrap()).read_line(&mut address).unwrap();
        let dir = std::env::temp_dir().join(format!("raye-clipboard-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let places = Places { settings: vec![dir.join("klipperrc")], history: dir.join("clipboard.json") };
        let shared = Arc::new(Mutex::new(Inner { clips: Clips::open(&places.history, places.read()), current: String::new(), looked: false, refill: None }));
        let (asks, asked) = async_channel::unbounded();
        let service = Service { shared, places, asks, panel: std::env::current_exe().ok() };
        let at = address.trim().to_owned();
        let serving = at.clone();
        std::thread::spawn(move || {
            future::block_on(async {
                let bus = serve(Some(&serving), service).await.unwrap();
                let turning = bus.executor().clone();
                future::or(async { bus.request_name(NAME).await.unwrap(); future::pending::<()>().await }, async {
                    loop {
                        turning.tick().await;
                    }
                })
                .await
            })
        });
        let bus = zbus::blocking::connection::Builder::address(at.as_str()).unwrap().build().unwrap();
        let proxy = zbus::blocking::Proxy::new(&bus, NAME, PATH, "org.kde.klipper.klipper").unwrap();
        let end = std::time::Instant::now() + Duration::from_secs(10);
        while proxy.call::<_, _, Vec<String>>("getClipboardHistoryMenu", &()).is_err() {
            assert!(std::time::Instant::now() < end, "never there");
            std::thread::sleep(Duration::from_millis(50));
        }
        let mut signals = proxy.receive_signal("clipboardHistoryUpdated").unwrap();
        for text in ["one", "two"] {
            proxy.call::<_, _, ()>("setClipboardContents", &(text,)).unwrap();
            signals.next().unwrap();
        }
        assert_eq!(proxy.call::<_, _, Vec<String>>("getClipboardHistoryMenu", &()).unwrap(), ["two", "one"]);
        assert_eq!(proxy.call::<_, _, String>("getClipboardHistoryItem", &(1i32,)).unwrap(), "one");
        assert_eq!(proxy.call::<_, _, String>("getClipboardHistoryItem", &(-1i32,)).unwrap(), "");
        assert_eq!(proxy.call::<_, _, String>("getClipboardContents", &()).unwrap(), "two");
        assert!(matches!(asked.recv_blocking(), Ok(Do::Copy(t)) if t == "one"));
        assert!(matches!(asked.recv_blocking(), Ok(Do::Copy(t)) if t == "two"));

        // the panel: an item of the history is pasted and stays, an emoji
        // passes through; other programs only copy, whatever they looked at
        let panel = zbus::blocking::connection::Builder::address(at.as_str()).unwrap().name(PANEL).unwrap().build().unwrap();
        let picks = zbus::blocking::Proxy::new(&panel, NAME, PATH, "org.kde.klipper.klipper").unwrap();
        picks.call::<_, _, ()>("setClipboardContents", &("one",)).unwrap();
        assert!(matches!(asked.recv_blocking(), Ok(Do::Paste { text, back: false }) if text == "one"));
        assert_eq!(picks.call::<_, _, String>("getClipboardContents", &()).unwrap(), "one");
        proxy.call::<_, _, ()>("setClipboardContents", &("two",)).unwrap();
        assert!(matches!(asked.recv_blocking(), Ok(Do::Copy(t)) if t == "two"));
        picks.call::<_, _, ()>("setClipboardContents", &("\u{1f600}",)).unwrap();
        assert!(matches!(asked.recv_blocking(), Ok(Do::Paste { back: true, .. })));
        assert_eq!(proxy.call::<_, _, Vec<String>>("getClipboardHistoryMenu", &()).unwrap(), ["two", "one"]);

        // the panel deletes "two": the others come back, and none is pasted
        proxy.call::<_, _, ()>("setClipboardContents", &("three",)).unwrap();
        assert!(matches!(asked.recv_blocking(), Ok(Do::Copy(t)) if t == "three"));
        picks.call::<_, _, ()>("clearClipboardHistory", &()).unwrap();
        for text in ["one", "three"] {
            picks.call::<_, _, ()>("setClipboardContents", &(text,)).unwrap();
            assert!(matches!(asked.recv_blocking(), Ok(Do::Copy(t)) if t == text), "{text} is pasted");
        }
        assert_eq!(proxy.call::<_, _, Vec<String>>("getClipboardHistoryMenu", &()).unwrap(), ["three", "one"]);
        // an emoji right after is still one, and leaves nothing behind
        picks.call::<_, _, String>("getClipboardContents", &()).unwrap();
        picks.call::<_, _, ()>("setClipboardContents", &("\u{1f600}",)).unwrap();
        assert!(matches!(asked.recv_blocking(), Ok(Do::Paste { back: true, .. })));
        // a look that led to nothing does not make a delete paste
        picks.call::<_, _, String>("getClipboardContents", &()).unwrap();
        picks.call::<_, _, ()>("clearClipboardHistory", &()).unwrap();
        for text in ["one", "three"] {
            picks.call::<_, _, ()>("setClipboardContents", &(text,)).unwrap();
            assert!(matches!(asked.recv_blocking(), Ok(Do::Copy(t)) if t == text), "{text} is pasted");
        }
        // and picks work again a moment later
        std::thread::sleep(AT_ONCE);
        picks.call::<_, _, ()>("setClipboardContents", &("one",)).unwrap();
        assert!(matches!(asked.recv_blocking(), Ok(Do::Paste { back: false, .. })));
        proxy.call::<_, _, ()>("setClipboardContents", &("two",)).unwrap();
        std::fs::write(dir.join("klipperrc"), "[General]\nMaxClipItems=1\nKeepClipboardContents=false\n").unwrap();
        proxy.call::<_, _, ()>("reloadConfig", &()).unwrap();
        assert_eq!(proxy.call::<_, _, Vec<String>>("getClipboardHistoryMenu", &()).unwrap(), ["two"]);
        assert!(!dir.join("clipboard.json").exists());
        proxy.call::<_, _, ()>("clearClipboardHistory", &()).unwrap();
        proxy.call::<_, _, ()>("clearClipboardContents", &()).unwrap();
        assert_eq!(proxy.call::<_, _, String>("getClipboardContents", &()).unwrap(), "");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = daemon.kill();
        let _ = daemon.wait();
    }
}
