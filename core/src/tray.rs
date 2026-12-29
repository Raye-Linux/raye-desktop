//! The tray: the icons programs register with org.kde.StatusNotifierWatcher
//! on the session bus, and their
//! menus. One thread and one D-Bus connection, asleep until a program says
//! something or the shell asks. A program that hangs only keeps its own icon
//! waiting.

use crate::tray_watcher::Watcher as NativeWatcher;
use crate::tray_model::{self as model, Item, Properties, Row};
use futures_lite::{future, StreamExt};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use zbus::message::Type;
use zbus::zvariant::{OwnedValue, Value};
use zbus::{Connection, MatchRule, Message, MessageStream};

const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const WATCHER_PATH: &str = "/StatusNotifierWatcher";
const ITEM: &str = "org.kde.StatusNotifierItem";
const MENU: &str = "com.canonical.dbusmenu";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
const BUS: &str = "org.freedesktop.DBus";
/// A program that does not answer in this time is left alone.
const PATIENCE: Duration = Duration::from_secs(5);

#[derive(Debug)]
pub enum Ask {
    Activate { key: String, x: i32, y: i32, token: String },
    Secondary { key: String, x: i32, y: i32 },
    ContextMenu { key: String, x: i32, y: i32 },
    Scroll { key: String, delta: i32 },
    /// the menu, or one of its submenus; `parent` 0 is the menu itself
    Menu { key: String, parent: i32 },
    Click { key: String, row: i32 },
}

/// A menu ready to be shown; `serial` goes up with every one.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Menu {
    pub key: String,
    pub parent: i32,
    pub serial: u64,
    pub rows: Vec<Row>,
}

#[derive(Clone, Default)]
struct Entry {
    item: Option<Item>,
    /// the unique name behind the item's bus name: signals come from it
    owner: String,
    path: String,
    menu: Option<String>,
}

#[derive(Default)]
struct State {
    /// in the order they registered
    order: Vec<String>,
    entries: HashMap<String, Entry>,
    menu: Menu,
}

type Shared = Arc<Mutex<State>>;
type Changed = Arc<dyn Fn() + Send + Sync>;

pub struct Tray {
    state: Shared,
    asks: async_channel::Sender<Ask>,
}

fn lock(state: &Shared) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

/// "name/path" as the watcher lists it; a bare name has the usual path.
fn split(key: &str) -> (&str, &str) {
    match key.find('/') {
        Some(at) => key.split_at(at),
        None => (key, "/StatusNotifierItem"),
    }
}

impl Tray {
    /// `changed` runs on the tray's thread.
    pub fn open(changed: impl Fn() + Send + Sync + 'static) -> Result<Tray, String> {
        Tray::open_at(None, changed)
    }

    fn open_at(address: Option<String>, changed: impl Fn() + Send + Sync + 'static) -> Result<Tray, String> {
        let state = Shared::default();
        let (asks, asked) = async_channel::unbounded();
        let worker = Worker { state: state.clone(), changed: Arc::new(changed), bus: None, address };
        std::thread::Builder::new()
            .name("tray".into())
            .stack_size(512 * 1024)
            .spawn(move || {
                if let Err(e) = future::block_on(worker.run(asked)) {
                    eprintln!("raye-desktop: the tray stopped: {e}");
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Tray { state, asks })
    }

    pub fn items(&self) -> Vec<Item> {
        let state = lock(&self.state);
        state.order.iter().filter_map(|k| state.entries.get(k)?.item.clone()).collect()
    }

    pub fn menu(&self) -> Menu {
        lock(&self.state).menu.clone()
    }

    pub fn ask(&self, ask: Ask) {
        let _ = self.asks.try_send(ask);
    }
}

#[derive(Clone)]
struct Worker {
    state: Shared,
    changed: Changed,
    bus: Option<Connection>,
    /// another bus than the session's, for the tests
    address: Option<String>,
}

enum Event {
    Message(Option<zbus::Result<Message>>),
    Ask(Result<Ask, async_channel::RecvError>),
}

impl Worker {
    fn bus(&self) -> &Connection {
        self.bus.as_ref().expect("connected before it is used")
    }

    async fn run(mut self, asked: async_channel::Receiver<Ask>) -> zbus::Result<()> {
        // our own thread turns the connection: none of zbus's
        let builder = match &self.address {
            Some(address) => zbus::connection::Builder::address(address.as_str())?,
            None => zbus::connection::Builder::session()?,
        };
        let bus = builder.internal_executor(false).method_timeout(PATIENCE).build().await?;
        self.bus = Some(bus.clone());
        let turning = bus.executor().clone();
        future::or(self.listen(asked), async move {
            loop {
                turning.tick().await;
            }
        })
        .await
    }

    async fn listen(&self, asked: async_channel::Receiver<Ask>) -> zbus::Result<()> {
        let mut messages = MessageStream::from(self.bus());
        let dbus = zbus::fdo::DBusProxy::new(self.bus()).await?;
        for interface in [WATCHER, ITEM] {
            dbus.add_match_rule(MatchRule::builder().msg_type(Type::Signal).interface(interface)?.build()).await?;
        }
        dbus.add_match_rule(
            MatchRule::builder().msg_type(Type::Signal).sender(BUS)?.member("NameOwnerChanged")?.build(),
        )
        .await?;
        self.bus().request_name(format!("org.kde.StatusNotifierHost-{}", std::process::id())).await?;
        self.bus().object_server().at(WATCHER_PATH, NativeWatcher::default()).await?;
        self.claim().await?;
        self.spawn(|w| async move { w.greet().await });
        loop {
            let event = future::or(async { Event::Message(messages.next().await) }, async { Event::Ask(asked.recv().await) });
            match event.await {
                Event::Message(Some(Ok(m))) => self.hear(&m),
                Event::Message(Some(Err(e))) => return Err(e),
                Event::Message(None) => return Ok(()),
                Event::Ask(Ok(ask)) => self.spawn(|w| async move { w.answer(ask).await }),
                Event::Ask(Err(_)) => return Ok(()),
            }
        }
    }

    fn spawn<F: std::future::Future<Output = ()> + Send + 'static>(&self, work: impl FnOnce(Worker) -> F) {
        self.bus().executor().spawn(work(self.clone()), "tray").detach();
    }

    async fn claim(&self) -> zbus::Result<()> {
        match self.bus().request_name_with_flags(WATCHER, zbus::fdo::RequestNameFlags::DoNotQueue.into()).await {
            Ok(_) | Err(zbus::Error::NameTaken) => Ok(()),
            Err(e) => Err(e),
        }
    }

    /// Says to the watcher that somebody shows the icons, and reads its list.
    async fn greet(&self) {
        let name = format!("org.kde.StatusNotifierHost-{}", std::process::id());
        if self.call(WATCHER, WATCHER_PATH, WATCHER, "RegisterStatusNotifierHost", &name).await.is_none() {
            return;
        }
        let Some(answer) = self.call(WATCHER, WATCHER_PATH, PROPERTIES, "Get", &(WATCHER, "RegisteredStatusNotifierItems")).await
        else {
            return;
        };
        let list = answer.body().deserialize::<OwnedValue>().ok().and_then(|v| Vec::<String>::try_from(v).ok());
        for key in list.unwrap_or_default() {
            self.add(&key);
        }
    }

    fn hear(&self, message: &Message) {
        let header = message.header();
        if message.message_type() != Type::Signal {
            return;
        }
        let member = header.member().map_or("", |m| m.as_str());
        match header.interface().map_or("", |i| i.as_str()) {
            WATCHER => {
                let Ok(key) = message.body().deserialize::<String>() else { return };
                match member {
                    "StatusNotifierItemRegistered" => self.add(&key),
                    "StatusNotifierItemUnregistered" => self.remove(&key),
                    _ => {}
                }
            }
            ITEM => {
                let sender = header.sender().map_or("", |s| s.as_str());
                let path = header.path().map_or("", |p| p.as_str());
                let state = lock(&self.state);
                let found = state.entries.iter().find(|(_, e)| e.owner == sender && e.path == path);
                if let Some(key) = found.map(|(k, _)| k.clone()) {
                    drop(state);
                    self.spawn(|w| async move { w.read(key).await });
                }
            }
            BUS if member == "NameOwnerChanged" && header.sender().is_some_and(|s| s.as_str() == BUS) => {
                let Ok((name, old, new)) = message.body().deserialize::<(String, String, String)>() else { return };
                if name != WATCHER {
                    if !old.is_empty() {
                        self.spawn(|w| async move {
                            if let Ok(place) = w.bus().object_server().interface::<_, NativeWatcher>(WATCHER_PATH).await {
                                let mut watcher = place.get_mut().await;
                                let _ = watcher.lost(&name, &old, place.signal_emitter()).await;
                            }
                        });
                    }
                    return;
                }
                if new.is_empty() {
                    // its icons go with it, and register again with the next one
                    *lock(&self.state) = State { menu: self.keep_menu(), ..State::default() };
                    (self.changed)();
                    self.spawn(|w| async move { let _ = w.claim().await; });
                } else {
                    self.spawn(|w| async move { w.greet().await });
                }
            }
            _ => {}
        }
    }

    fn keep_menu(&self) -> Menu {
        lock(&self.state).menu.clone()
    }

    fn add(&self, key: &str) {
        let (name, path) = split(key);
        if name.is_empty() {
            return;
        }
        {
            let mut state = lock(&self.state);
            if state.entries.contains_key(key) {
                return;
            }
            state.order.push(key.to_owned());
            state.entries.insert(key.to_owned(), Entry { path: path.to_owned(), ..Entry::default() });
        }
        let key = key.to_owned();
        self.spawn(|w| async move { w.read(key).await });
    }

    fn remove(&self, key: &str) {
        let mut state = lock(&self.state);
        state.order.retain(|k| k != key);
        if state.entries.remove(key).is_some() {
            drop(state);
            (self.changed)();
        }
    }

    /// Reads everything about an icon again.
    async fn read(&self, key: String) {
        let (name, path) = split(&key);
        let owner = match self.call(BUS, "/org/freedesktop/DBus", BUS, "GetNameOwner", &name).await {
            Some(m) => m.body().deserialize::<String>().unwrap_or_default(),
            None => return self.remove(&key),
        };
        if let Some(e) = lock(&self.state).entries.get_mut(&key) {
            e.owner = owner;
        }
        let Some(answer) = self.call(name, path, PROPERTIES, "GetAll", &(ITEM,)).await else { return };
        let Ok(properties) = answer.body().deserialize::<Properties>() else { return };
        let item = model::item(&key, &properties);
        let mut state = lock(&self.state);
        let Some(entry) = state.entries.get_mut(&key) else { return };
        entry.menu = model::menu_path(&properties);
        if entry.item.as_ref() == Some(&item) {
            return;
        }
        entry.item = Some(item);
        drop(state);
        (self.changed)();
    }

    async fn answer(&self, ask: Ask) {
        match ask {
            Ask::Activate { key, x, y, token } => {
                let (name, path) = split(&key);
                if !token.is_empty() {
                    self.call(name, path, ITEM, "ProvideXdgActivationToken", &token).await;
                }
                // some programs only have a menu
                // (one that is only slow to answer is not one of them)
                let answer = self.bus().call_method(Some(name), path, Some(ITEM), "Activate", &(x, y)).await;
                if matches!(answer, Err(zbus::Error::MethodError(..))) {
                    self.show_menu(key, 0).await;
                }
            }
            Ask::Secondary { key, x, y } => {
                let (name, path) = split(&key);
                self.call(name, path, ITEM, "SecondaryActivate", &(x, y)).await;
            }
            // it has no menu to draw here: it opens its own
            Ask::ContextMenu { key, x, y } => {
                let (name, path) = split(&key);
                self.call(name, path, ITEM, "ContextMenu", &(x, y)).await;
            }
            Ask::Scroll { key, delta } => {
                let (name, path) = split(&key);
                self.call(name, path, ITEM, "Scroll", &(delta, "vertical")).await;
            }
            Ask::Menu { key, parent } => self.show_menu(key, parent).await,
            Ask::Click { key, row } => {
                let Some(menu) = self.menu_of(&key) else { return };
                let (name, _) = split(&key);
                self.call(name, &menu, MENU, "Event", &(row, "clicked", Value::from(0i32), 0u32)).await;
            }
        }
    }

    fn menu_of(&self, key: &str) -> Option<String> {
        lock(&self.state).entries.get(key)?.menu.clone()
    }

    async fn show_menu(&self, key: String, parent: i32) {
        let Some(menu) = self.menu_of(&key) else { return };
        let (name, _) = split(&key);
        // many programs fill their menu now; a submenu is asked for when opened
        self.call(name, &menu, MENU, "AboutToShow", &(parent,)).await;
        let Some(answer) = self.call(name, &menu, MENU, "GetLayout", &(parent, 1i32, Vec::<String>::new())).await else { return };
        let body = answer.body();
        // (revision, layout)
        let Ok(answer) = body.deserialize::<zbus::zvariant::Structure>() else { return };
        let Some(layout) = answer.fields().get(1) else { return };
        let rows = model::rows(layout);
        {
            let mut state = lock(&self.state);
            let serial = state.menu.serial + 1;
            state.menu = Menu { key, parent, serial, rows };
        }
        (self.changed)();
    }

    async fn call<B>(&self, name: &str, path: &str, interface: &str, member: &str, body: &B) -> Option<Message>
    where
        B: serde::Serialize + zbus::zvariant::DynamicType + Sync,
    {
        self.bus().call_method(Some(name), path, Some(interface), member, body).await.ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::process::{Child, Command, Stdio};
    use std::sync::mpsc;
    use zbus::zvariant::{ObjectPath, StructureBuilder};

    #[test]
    fn a_bare_name_has_the_usual_path() {
        assert_eq!(split(":1.4/Tray"), (":1.4", "/Tray"));
        assert_eq!(split("org.a.B"), ("org.a.B", "/StatusNotifierItem"));
    }

    /// A bus of its own, so nothing of the session is touched.
    struct Bus(Child, String);
    impl Bus {
        fn start() -> Bus {
            let mut child = Command::new("dbus-daemon")
                .args(["--session", "--nofork", "--print-address"])
                .stdout(Stdio::piped())
                .spawn()
                .expect("dbus-daemon");
            let mut line = String::new();
            BufReader::new(child.stdout.take().unwrap()).read_line(&mut line).unwrap();
            Bus(child, line.trim().to_owned())
        }
    }
    impl Drop for Bus {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    struct Watcher(Vec<String>);
    #[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
    impl Watcher {
        fn register_status_notifier_host(&self, _name: &str) {}
        #[zbus(property)]
        fn registered_status_notifier_items(&self) -> Vec<String> {
            self.0.clone()
        }
        #[zbus(signal)]
        async fn status_notifier_item_registered(to: &zbus::object_server::SignalEmitter<'_>, key: &str) -> zbus::Result<()>;
        #[zbus(signal)]
        async fn status_notifier_item_unregistered(to: &zbus::object_server::SignalEmitter<'_>, key: &str) -> zbus::Result<()>;
    }

    /// A program with a menu and no Activate, as Ayatana's are.
    struct Program(String, mpsc::Sender<(i32, i32)>);
    #[zbus::interface(name = "org.kde.StatusNotifierItem")]
    impl Program {
        #[zbus(property)]
        fn id(&self) -> String {
            "chat".into()
        }
        #[zbus(property)]
        fn title(&self) -> String {
            self.0.clone()
        }
        fn context_menu(&self, x: i32, y: i32) {
            let _ = self.1.send((x, y));
        }
        #[zbus(property)]
        fn menu(&self) -> ObjectPath<'static> {
            ObjectPath::from_static_str_unchecked("/Menu")
        }
        #[zbus(signal)]
        async fn new_title(to: &zbus::object_server::SignalEmitter<'_>) -> zbus::Result<()>;
    }

    struct ItsMenu(mpsc::Sender<i32>);
    type Props = HashMap<String, Value<'static>>;
    #[zbus::interface(name = "com.canonical.dbusmenu")]
    impl ItsMenu {
        fn about_to_show(&self, _id: i32) -> bool {
            false
        }
        fn get_layout(&self, parent: i32, _depth: i32, _names: Vec<String>) -> (u32, (i32, Props, Vec<Value<'static>>)) {
            let p = Props::from([("label".to_owned(), Value::from("_Quit"))]);
            let row = StructureBuilder::new().add_field(7i32).add_field(p).add_field(Vec::<Value>::new()).build().unwrap();
            (1, (parent, Props::new(), vec![Value::from(row)]))
        }
        fn event(&self, id: i32, _kind: &str, _data: Value<'_>, _time: u32) {
            let _ = self.0.send(id);
        }
    }

    fn wait(heard: &mpsc::Receiver<()>, what: &str, done: impl Fn() -> bool) {
        let end = std::time::Instant::now() + Duration::from_secs(10);
        while !done() {
            assert!(std::time::Instant::now() < end, "never: {what}");
            let _ = heard.recv_timeout(Duration::from_millis(200));
        }
    }

    #[test]
    fn a_program_comes_changes_shows_its_menu_and_goes() {
        let bus = Bus::start();
        let (tell, heard) = mpsc::channel();
        let (clicked, clicks) = mpsc::channel();
        let (asked, own_menu) = mpsc::channel();
        let serve = |name: &'static str| zbus::blocking::connection::Builder::address(bus.1.as_str()).unwrap().name(name).unwrap();
        let program = serve("org.example.Chat")
            .serve_at("/Tray", Program("Chat".into(), asked))
            .unwrap()
            .serve_at("/Menu", ItsMenu(clicked))
            .unwrap()
            .build()
            .unwrap();
        let key = "org.example.Chat/Tray";
        let watcher = serve(WATCHER).serve_at(WATCHER_PATH, Watcher(vec![key.into()])).unwrap().build().unwrap();
        // An existing watcher remains authoritative until it leaves.
        let tray = Tray::open_at(Some(bus.1.clone()), move || {
            let _ = tell.send(());
        }).unwrap();
        wait(&heard, "the icon", || tray.items().len() == 1);
        assert_eq!((tray.items()[0].title.as_str(), tray.items()[0].has_menu), ("Chat", true));

        let place = program.object_server().interface::<_, Program>("/Tray").unwrap();
        place.get_mut().0 = "Chat (2)".into();
        zbus::block_on(Program::new_title(place.signal_emitter())).unwrap();
        wait(&heard, "the new title", || tray.items()[0].title == "Chat (2)");

        // no Activate: its menu instead
        tray.ask(Ask::Activate { key: key.into(), x: 1, y: 1, token: String::new() });
        wait(&heard, "the menu", || tray.menu().serial == 1);
        assert_eq!((tray.menu().key.as_str(), tray.menu().rows[0].text.as_str()), (key, "Quit"));
        tray.ask(Ask::Click { key: key.into(), row: 7 });
        assert_eq!(clicks.recv_timeout(Duration::from_secs(10)), Ok(7));
        tray.ask(Ask::ContextMenu { key: key.into(), x: 3, y: 4 });
        assert_eq!(own_menu.recv_timeout(Duration::from_secs(10)), Ok((3, 4)));

        let place = watcher.object_server().interface::<_, Watcher>(WATCHER_PATH).unwrap();
        zbus::block_on(Watcher::status_notifier_item_unregistered(place.signal_emitter(), key)).unwrap();
        wait(&heard, "the icon going", || tray.items().is_empty());

        zbus::block_on(Watcher::status_notifier_item_registered(place.signal_emitter(), key)).unwrap();
        wait(&heard, "the icon again", || tray.items().len() == 1);
        drop(place);
        watcher.close().unwrap();
        wait(&heard, "the end of the watcher", || tray.items().is_empty());
        let daemon = zbus::blocking::fdo::DBusProxy::new(&program).unwrap();
        wait(&heard, "the native watcher taking over", || daemon.name_has_owner(WATCHER.try_into().unwrap()).unwrap());
        let native = zbus::blocking::Proxy::new(&program, WATCHER, WATCHER_PATH, WATCHER).unwrap();
        native.call::<_, _, ()>("RegisterStatusNotifierItem", &"/Tray").unwrap();
        wait(&heard, "the icon after takeover", || tray.items().len() == 1);
    }

    #[test]
    fn native_watcher_accepts_both_forms_and_removes_disconnected_items() {
        let bus = Bus::start();
        let (tell, heard) = mpsc::channel();
        let tray = Tray::open_at(Some(bus.1.clone()), move || { let _ = tell.send(()); }).unwrap();
        let (asked, _own_menu) = mpsc::channel();
        let program = zbus::blocking::connection::Builder::address(bus.1.as_str()).unwrap()
            .name("org.example.Chat").unwrap()
            .serve_at("/Tray", Program("Chat".into(), asked.clone())).unwrap()
            .serve_at("/StatusNotifierItem", Program("Mail".into(), asked)).unwrap()
            .build().unwrap();
        let daemon = zbus::blocking::fdo::DBusProxy::new(&program).unwrap();
        wait(&heard, "the watcher name", || daemon.name_has_owner(WATCHER.try_into().unwrap()).unwrap());
        let watcher = zbus::blocking::Proxy::new(&program, WATCHER, WATCHER_PATH, WATCHER).unwrap();
        wait(&heard, "a native host", || watcher.get_property::<bool>("IsStatusNotifierHostRegistered").unwrap_or(false));
        assert_eq!(watcher.get_property::<i32>("ProtocolVersion").unwrap(), 0);
        for service in ["/Tray", "/Tray", "org.example.Chat"] {
            watcher.call::<_, _, ()>("RegisterStatusNotifierItem", &service).unwrap();
        }
        assert!(watcher.call::<_, _, ()>("RegisterStatusNotifierItem", &"/invalid path").is_err());
        assert!(watcher.call::<_, _, ()>("RegisterStatusNotifierItem", &WATCHER).is_err());
        wait(&heard, "both native registrations", || tray.items().len() == 2);
        let items: Vec<String> = watcher.get_property("RegisteredStatusNotifierItems").unwrap();
        assert_eq!(items.len(), 2);
        assert!(items.contains(&"org.example.Chat/StatusNotifierItem".to_string()));
        program.release_name("org.example.Chat").unwrap();
        wait(&heard, "well-known name released", || tray.items().len() == 1);
        drop(watcher);
        program.close().unwrap();
        wait(&heard, "unique name released", || tray.items().is_empty());
    }
}
