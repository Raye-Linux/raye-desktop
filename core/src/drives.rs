//! The removable drives, from UDisks2 on the system bus: what is plugged in,
//! mounting and ejecting. One thread, asleep until UDisks2 or the shell says
//! something. The words and what happens by itself are the host's.

use async_io::Timer;
use futures_lite::{future, StreamExt};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};
use zbus::{message::Type, MatchRule, MessageStream};

const UDISKS: &str = "org.freedesktop.UDisks2";
const ROOT: &str = "/org/freedesktop/UDisks2";
const BLOCK: &str = "org.freedesktop.UDisks2.Block";
const DRIVE: &str = "org.freedesktop.UDisks2.Drive";
const FILESYSTEM: &str = "org.freedesktop.UDisks2.Filesystem";
/// A drive's volumes come one after the other: read them once it is quiet for
/// this long, or after so many times.
const SETTLE: Duration = Duration::from_millis(200);
const MOST_SETTLES: usize = 10;

type Interfaces = HashMap<String, HashMap<String, OwnedValue>>;
type Objects = HashMap<OwnedObjectPath, Interfaces>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    UsbDrive,
    MemoryCard,
    Disc,
    Drive,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Volume {
    pub id: String,
    /// Its label; empty when it has none.
    pub name: String,
    pub size: u64,
    /// Where it is mounted; empty: nowhere.
    pub path: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Device {
    pub id: String,
    pub kind: Kind,
    pub size: u64,
    pub volumes: Vec<Volume>,
}

/// What the host tells the user, once each.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "what", rename_all = "camelCase")]
pub enum News {
    Plugged { device: Device },
    Safe { device: Device },
    Busy { device: Device, programs: Vec<String> },
    Open { path: String },
}

#[derive(Debug)]
pub enum Ask {
    Mount(String),
    Open(String),
    Eject(String),
}

fn value<'a, T: TryFrom<&'a Value<'a>>>(of: &'a Interfaces, interface: &str, name: &str) -> Option<T> {
    T::try_from(of.get(interface)?.get(name)?).ok()
}

fn path_of(of: &Interfaces, name: &str) -> Option<OwnedObjectPath> {
    let path: zbus::zvariant::ObjectPath = value(of, BLOCK, name)?;
    (path.as_str() != "/").then(|| path.to_owned().into())
}

/// The drive a volume is on; an unlocked one is on the drive of the locked one.
fn drive_of(all: &Objects, block: &Interfaces) -> Option<OwnedObjectPath> {
    path_of(block, "Drive").or_else(|| path_of(all.get(&path_of(block, "CryptoBackingDevice")?)?, "Drive"))
}

/// The places a volume is mounted, from UDisks2's NUL-ended bytes.
fn mount_points(of: &Interfaces) -> Vec<Vec<u8>> {
    let points = of.get(FILESYSTEM).and_then(|f| f.get("MountPoints")).and_then(|v| v.try_clone().ok());
    let points: Vec<Vec<u8>> = points.and_then(|v| v.try_into().ok()).unwrap_or_default();
    points.into_iter().map(|p| p.strip_suffix(&[0]).unwrap_or(&p).to_vec()).collect()
}

fn mount_point(of: &Interfaces) -> String {
    mount_points(of).first().map(|p| String::from_utf8_lossy(p).into_owned()).unwrap_or_default()
}

/// Every volume of a drive that is mounted and where, the ones we never list too.
fn mounted_on(all: &Objects, drive: &str) -> Vec<(String, Vec<PathBuf>)> {
    let place = |p: Vec<u8>| PathBuf::from(std::ffi::OsString::from_vec(p));
    all.iter()
        .filter(|(_, block)| drive_of(all, block).is_some_and(|d| d.as_str() == drive))
        .map(|(id, block)| (id.to_string(), mount_points(block).into_iter().map(place).collect::<Vec<_>>()))
        .filter(|(_, places)| !places.is_empty())
        .collect()
}

fn kind_of(drive: &Interfaces) -> Kind {
    let text = |name| value::<&str>(drive, DRIVE, name).unwrap_or_default();
    let media = text("Media");
    if value(drive, DRIVE, "Optical").unwrap_or(false) || media.starts_with("optical") {
        Kind::Disc
    } else if media.starts_with("flash") && media != "flash" {
        Kind::MemoryCard
    } else if text("ConnectionBus") == "usb" {
        Kind::UsbDrive
    } else {
        Kind::Drive
    }
}

/// The drives a person can take out, with a volume that can be read.
fn devices(all: &Objects) -> Vec<Device> {
    let mut out: Vec<Device> = Vec::new();
    let mut blocks: Vec<_> = all.iter().filter(|(_, i)| i.contains_key(FILESYSTEM)).collect();
    blocks.sort_by_key(|(path, _)| path.as_str());
    for (path, block) in blocks {
        if value(block, BLOCK, "HintIgnore").unwrap_or(false) {
            continue;
        }
        let Some((id, drive)) = drive_of(all, block).and_then(|d| all.get_key_value(&d)) else { continue };
        let is = |name| value(drive, DRIVE, name).unwrap_or(false);
        let bus: &str = value(drive, DRIVE, "ConnectionBus").unwrap_or_default();
        if !is("Removable") && !is("MediaRemovable") && !matches!(bus, "usb" | "ieee1394") {
            continue;
        }
        let volume = Volume {
            id: path.to_string(),
            name: value::<&str>(block, BLOCK, "IdLabel").unwrap_or_default().to_owned(),
            size: value(block, BLOCK, "Size").unwrap_or_default(),
            path: mount_point(block),
        };
        match out.iter_mut().find(|d| d.id == id.as_str()) {
            Some(device) => device.volumes.push(volume),
            None => out.push(Device {
                id: id.to_string(),
                kind: kind_of(drive),
                size: value(drive, DRIVE, "Size").unwrap_or_default(),
                volumes: vec![volume],
            }),
        }
    }
    out
}

/// The user's own programs with something open under one of the places.
fn programs_using(proc: &Path, places: &[PathBuf]) -> Vec<String> {
    let inside = |link: PathBuf| std::fs::read_link(link).is_ok_and(|to| places.iter().any(|p| to.starts_with(p)));
    let mut out = Vec::new();
    for entry in std::fs::read_dir(proc).into_iter().flatten().flatten() {
        if !entry.file_name().as_bytes().iter().all(u8::is_ascii_digit) {
            continue;
        }
        let at = entry.path();
        let open = || std::fs::read_dir(at.join("fd")).into_iter().flatten().flatten().any(|fd| inside(fd.path()));
        if inside(at.join("cwd")) || open() {
            out.extend(std::fs::read_to_string(at.join("comm")).map(|name| name.trim().to_owned()));
        }
    }
    out.sort();
    out.dedup();
    out
}

#[derive(Default)]
struct State {
    devices: Vec<Device>,
    /// Drives already said to be there.
    greeted: HashSet<String>,
    ejecting: HashSet<String>,
    /// The drives of the volumes being mounted now.
    mounting: Vec<String>,
    news: Vec<News>,
}

struct Worker {
    bus: zbus::Connection,
    state: Arc<Mutex<State>>,
    changed: Host,
}

/// Tells the host, until it closes the drives.
type Host = Arc<Mutex<Option<Box<dyn Fn() + Send>>>>;

pub struct Drives {
    state: Arc<Mutex<State>>,
    asks: async_channel::Sender<Ask>,
    changed: Host,
}

/// Once this is over the host is not called any more; the thread ends by itself.
impl Drop for Drives {
    fn drop(&mut self) {
        *lock(&self.changed) = None;
        self.asks.close();
    }
}

fn lock<T>(state: &Mutex<T>) -> MutexGuard<'_, T> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

impl Drives {
    pub fn open(changed: impl Fn() + Send + 'static) -> std::io::Result<Drives> {
        Self::open_at(None, changed)
    }

    fn open_at(address: Option<String>, changed: impl Fn() + Send + 'static) -> std::io::Result<Drives> {
        let state = Arc::new(Mutex::new(State::default()));
        let (asks, asked) = async_channel::unbounded();
        let shared = state.clone();
        let host: Host = Arc::new(Mutex::new(Some(Box::new(changed))));
        let told = host.clone();
        std::thread::Builder::new().name("drives".into()).stack_size(512 * 1024).spawn(move || {
            let run = async {
                let builder = match &address {
                    Some(address) => zbus::connection::Builder::address(address.as_str())?,
                    None => zbus::connection::Builder::system()?,
                };
                let bus = builder.internal_executor(false).build().await?;
                let turning = bus.executor().clone();
                let worker = Arc::new(Worker { bus, state: shared, changed: told });
                future::or(worker.run(asked), async {
                    loop {
                        turning.tick().await;
                    }
                })
                .await
            };
            if let Err::<(), zbus::Error>(e) = future::block_on(run) {
                eprintln!("raye-desktop: no removable drives: {e}");
            }
        })?;
        Ok(Drives { state, asks, changed: host })
    }

    pub fn devices(&self) -> Vec<Device> {
        lock(&self.state).devices.clone()
    }

    /// What happened since the last time.
    pub fn news(&self) -> Vec<News> {
        std::mem::take(&mut lock(&self.state).news)
    }

    pub fn ask(&self, ask: Ask) {
        let _ = self.asks.try_send(ask);
    }
}

impl Worker {
    async fn run(self: Arc<Self>, asked: async_channel::Receiver<Ask>) -> zbus::Result<()> {
        let rule = MatchRule::builder().msg_type(Type::Signal).sender(UDISKS)?.path_namespace(ROOT)?.build();
        let mut signals = MessageStream::for_match_rule(rule, &self.bus, None).await?;
        // always emptied: a full queue of signals would hold back the answers too
        let (news, dirty) = async_channel::bounded(1);
        let listen = async move {
            while let Some(message) = signals.next().await {
                if message.is_ok_and(|m| concerns(&m)) {
                    let _ = news.try_send(());
                }
            }
        };
        self.bus.executor().spawn(listen, "drive signals").detach();
        // what is there at the sign-in was plugged in before
        self.read(false).await;
        loop {
            let signal = async { dirty.recv().await.map(|()| None).map_err(|_| true) };
            let ask = async { asked.recv().await.map(Some).map_err(|_| false) };
            match future::or(signal, ask).await {
                Ok(Some(ask)) => {
                    let worker = self.clone();
                    self.bus.executor().spawn(async move { worker.answer(ask).await }, "drive").detach();
                }
                Ok(None) => {
                    for _ in 0..MOST_SETTLES {
                        Timer::after(SETTLE).await;
                        if dirty.try_recv().is_err() {
                            break;
                        }
                    }
                    self.read(true).await;
                }
                Err(true) => return Err(zbus::Error::Failure("the system bus is gone".into())),
                Err(false) => return Ok(()), // closed by the host
            }
        }
    }

    async fn objects(&self) -> zbus::Result<Objects> {
        self.bus
            .call_method(Some(UDISKS), ROOT, Some("org.freedesktop.DBus.ObjectManager"), "GetManagedObjects", &())
            .await?
            .body()
            .deserialize()
    }

    async fn read(&self, greet: bool) {
        let all = match self.objects().await {
            Ok(all) => all,
            Err(e) => return eprintln!("raye-desktop: UDisks2 does not say which drives there are: {e}"),
        };
        let found = devices(&all);
        let mut state = lock(&self.state);
        state.greeted.retain(|id| found.iter().any(|d| d.id == *id));
        for device in &found {
            if state.greeted.insert(device.id.clone()) && greet {
                state.news.push(News::Plugged { device: device.clone() });
            }
        }
        // the first answer counts even when empty: what comes later is new
        let changed = !greet || state.devices != found || !state.news.is_empty();
        state.devices = found;
        drop(state);
        if changed {
            self.call_host();
        }
    }

    fn tell(&self, news: News) {
        lock(&self.state).news.push(news);
        self.call_host();
    }

    fn call_host(&self) {
        if let Some(changed) = &*lock(&self.changed) {
            changed();
        }
    }

    async fn call(&self, path: &str, interface: &str, method: &str) -> zbus::Result<zbus::Message> {
        let options: HashMap<&str, Value<'_>> = HashMap::new();
        self.bus.call_method(Some(UDISKS), path, Some(interface), method, &(options,)).await
    }

    /// Where the volume is, mounted if it was not; not on a drive on its way out.
    async fn mount(&self, id: &str) -> Option<String> {
        let drive = {
            let mut state = lock(&self.state);
            let device = state.devices.iter().find(|d| d.volumes.iter().any(|v| v.id == id))?;
            let drive = device.id.clone();
            if state.ejecting.contains(&drive) {
                return None;
            }
            state.mounting.push(drive.clone());
            drive
        };
        let answer = self.call(id, FILESYSTEM, "Mount").await.and_then(|m| m.body().deserialize::<String>());
        let place = match answer {
            Ok(path) => Some(path),
            // mounted already, by us a moment ago or by another program
            Err(e) => {
                let all = self.objects().await.unwrap_or_default();
                let there = all.iter().find(|(path, _)| path.as_str() == id).map(|(_, block)| mount_point(block));
                let there = there.filter(|path| !path.is_empty());
                if there.is_none() {
                    eprintln!("raye-desktop: a volume was not mounted: {e}");
                }
                there
            }
        };
        let mut state = lock(&self.state);
        if let Some(at) = state.mounting.iter().position(|d| *d == drive) {
            state.mounting.swap_remove(at);
        }
        place
    }

    async fn answer(&self, ask: Ask) {
        match ask {
            Ask::Mount(id) => {
                self.mount(&id).await;
            }
            Ask::Open(id) => {
                if let Some(path) = self.mount(&id).await {
                    self.tell(News::Open { path });
                }
            }
            Ask::Eject(id) => {
                let device = {
                    let mut state = lock(&self.state);
                    let Some(device) = state.devices.iter().find(|d| d.id == id).cloned() else { return };
                    if !state.ejecting.insert(id.clone()) {
                        return;
                    }
                    device
                };
                self.eject(device).await;
                lock(&self.state).ejecting.remove(&id);
            }
        }
    }

    /// Unmounts every volume, then lets the drive go. "Safe" is only said when
    /// nothing of it is mounted any more (that writes the last of the files)
    /// and UDisks2 let it go.
    async fn eject(&self, device: Device) {
        let mut places = Vec::new();
        match self.let_go(&device, &mut places).await {
            Ok(()) => self.tell(News::Safe { device }),
            Err(e) => {
                eprintln!("raye-desktop: a drive is still in use: {e}");
                self.tell(News::Busy { device, programs: programs_using(Path::new("/proc"), &places) });
            }
        }
    }

    async fn let_go(&self, device: &Device, places: &mut Vec<PathBuf>) -> zbus::Result<()> {
        let busy = |why: &str| zbus::Error::Failure(why.into());
        if lock(&self.state).mounting.contains(&device.id) {
            return Err(busy("a volume is being mounted"));
        }
        // as it is now, not as it was at the last signal
        let mounted = mounted_on(&self.objects().await?, &device.id);
        *places = mounted.iter().flat_map(|(_, places)| places.clone()).collect();
        let mut failed = None;
        for (id, places) in &mounted {
            for _ in places {
                failed = self.call(id, FILESYSTEM, "Unmount").await.err().or(failed);
            }
        }
        if let Some(e) = failed {
            return Err(e);
        }
        let all = self.objects().await?;
        if !mounted_on(&all, &device.id).is_empty() {
            return Err(busy("a volume is mounted again"));
        }
        let drive = all.iter().find(|(path, _)| path.as_str() == device.id).map(|(_, drive)| drive);
        let can = |name| drive.and_then(|d| value(d, DRIVE, name)).unwrap_or(false);
        let method = match device.kind {
            Kind::Disc => "Eject",
            _ if can("CanPowerOff") => "PowerOff",
            // a card in its reader: nothing to switch off, it can be taken out
            _ => return Ok(()),
        };
        self.call(&device.id, DRIVE, method).await.map(|_| ())
    }
}

/// A drive or a volume that came, went or changed; not its temperature.
fn concerns(message: &zbus::Message) -> bool {
    let header = message.header();
    match header.member().map(|m| m.as_str()) {
        Some("InterfacesAdded" | "InterfacesRemoved") => true,
        Some("PropertiesChanged") => message
            .body()
            .deserialize::<(String, HashMap<String, OwnedValue>, Vec<String>)>()
            .is_ok_and(|(interface, ..)| [BLOCK, DRIVE, FILESYSTEM].contains(&interface.as_str())),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::process::{Child, Command, Stdio};
    use std::sync::mpsc;
    use zbus::zvariant::ObjectPath;

    fn object(interfaces: &[(&str, &[(&str, Value<'_>)])]) -> Interfaces {
        let names = |list: &[(&str, Value<'_>)]| list.iter().map(|(n, v)| ((*n).to_owned(), v.try_to_owned().unwrap())).collect();
        interfaces.iter().map(|(i, list)| ((*i).to_owned(), names(list))).collect()
    }
    fn at(name: &str) -> OwnedObjectPath {
        ObjectPath::try_from(format!("{ROOT}/{name}")).unwrap().into()
    }
    fn on(name: &str) -> Value<'static> {
        Value::from(ObjectPath::try_from(format!("{ROOT}/{name}")).unwrap())
    }

    #[test]
    fn only_drives_a_person_can_take_out_are_listed() {
        let none = || Value::from(ObjectPath::try_from("/").unwrap());
        let all: Objects = HashMap::from([
            (at("drives/disk"), object(&[(DRIVE, &[("ConnectionBus", "".into()), ("Removable", false.into())])])),
            (at("drives/stick"), object(&[(DRIVE, &[("ConnectionBus", "usb".into()), ("Size", 8_000u64.into()), ("Media", "".into())])])),
            (at("drives/card"), object(&[(DRIVE, &[("MediaRemovable", true.into()), ("Media", "flash_sd".into())])])),
            (at("block/sda1"), object(&[(BLOCK, &[("Drive", on("drives/disk"))]), (FILESYSTEM, &[])])),
            (at("block/sdb1"), object(&[(BLOCK, &[("Drive", on("drives/stick")), ("IdLabel", "MUSIC".into())]),
                (FILESYSTEM, &[("MountPoints", Value::from(vec![b"/media/u/MUSIC\0".to_vec()]))])])),
            (at("block/sdb2"), object(&[(BLOCK, &[("Drive", on("drives/stick")), ("HintIgnore", true.into())]), (FILESYSTEM, &[])])),
            // a locked volume, and what is in it once unlocked
            (at("block/sdb3"), object(&[(BLOCK, &[("Drive", on("drives/stick"))])])),
            (at("block/dm0"), object(&[(BLOCK, &[("Drive", none()), ("CryptoBackingDevice", on("block/sdb3"))]), (FILESYSTEM, &[])])),
            (at("block/mmc"), object(&[(BLOCK, &[("Drive", on("drives/card"))]), (FILESYSTEM, &[])])),
        ]);
        let found = devices(&all);
        let names: Vec<_> = found.iter().map(|d| (d.id.rsplit('/').next().unwrap(), d.kind, d.volumes.len())).collect();
        assert_eq!(names, [("stick", Kind::UsbDrive, 2), ("card", Kind::MemoryCard, 1)]);
        let mounted = mounted_on(&all, at("drives/stick").as_str());
        let places: Vec<_> = mounted.iter().map(|(id, p)| (id.rsplit('/').next().unwrap(), p.len())).collect();
        assert_eq!(places, [("sdb1", 1)]);
        let music = found[0].volumes.iter().find(|v| v.name == "MUSIC").unwrap();
        assert_eq!((music.path.as_str(), found[0].size), ("/media/u/MUSIC", 8_000));
    }

    #[test]
    fn a_program_with_a_file_open_there_is_named() {
        let dir = std::env::temp_dir().join(format!("raye-drives-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("stick")).unwrap();
        let place = dir.join("stick").canonicalize().unwrap();
        let mut child = Command::new("sleep").arg("20").current_dir(&place).spawn().unwrap();
        let named = programs_using(Path::new("/proc"), std::slice::from_ref(&place));
        let _ = child.kill();
        let _ = child.wait();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(named.contains(&"sleep".to_owned()), "{named:?}");
    }

    struct Bus(Child, String);
    impl Bus {
        fn start() -> Bus {
            let mut daemon = Command::new("dbus-daemon")
                .args(["--session", "--nofork", "--print-address"])
                .stdout(Stdio::piped())
                .spawn()
                .expect("dbus-daemon");
            let mut address = String::new();
            BufReader::new(daemon.stdout.take().unwrap()).read_line(&mut address).unwrap();
            Bus(daemon, address.trim().to_owned())
        }
    }
    impl Drop for Bus {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    struct FakeBlock;
    #[zbus::interface(name = "org.freedesktop.UDisks2.Block")]
    impl FakeBlock {
        #[zbus(property)]
        fn drive(&self) -> OwnedObjectPath {
            at("drives/stick")
        }
        #[zbus(property)]
        fn id_label(&self) -> &str {
            "MUSIC"
        }
    }
    /// Says when it is switched off, which it refuses the first time.
    struct FakeDrive(mpsc::Sender<&'static str>, bool);
    #[zbus::interface(name = "org.freedesktop.UDisks2.Drive")]
    impl FakeDrive {
        #[zbus(property)]
        fn connection_bus(&self) -> &str {
            "usb"
        }
        #[zbus(property)]
        fn can_power_off(&self) -> bool {
            true
        }
        fn power_off(&mut self, _options: HashMap<String, OwnedValue>) -> zbus::fdo::Result<()> {
            if std::mem::take(&mut self.1) {
                return Err(zbus::fdo::Error::Failed("the drive is in use".into()));
            }
            let _ = self.0.send("off");
            Ok(())
        }
    }
    struct FakeFilesystem {
        mounted: bool,
        busy: bool,
    }
    #[zbus::interface(name = "org.freedesktop.UDisks2.Filesystem")]
    impl FakeFilesystem {
        #[zbus(property)]
        fn mount_points(&self) -> Vec<Vec<u8>> {
            if self.mounted { vec![b"/nowhere/MUSIC\0".to_vec()] } else { Vec::new() }
        }
        async fn mount(&mut self, _options: HashMap<String, OwnedValue>,
            #[zbus(signal_emitter)] to: zbus::object_server::SignalEmitter<'_>) -> String {
            self.mounted = true;
            let _ = self.mount_points_changed(&to).await;
            "/nowhere/MUSIC".into()
        }
        async fn unmount(&mut self, _options: HashMap<String, OwnedValue>,
            #[zbus(signal_emitter)] to: zbus::object_server::SignalEmitter<'_>) -> zbus::fdo::Result<()> {
            if std::mem::take(&mut self.busy) {
                return Err(zbus::fdo::Error::Failed("target is busy".into()));
            }
            self.mounted = false;
            let _ = self.mount_points_changed(&to).await;
            Ok(())
        }
    }

    fn wait(heard: &mpsc::Receiver<()>, what: &str, mut done: impl FnMut() -> bool) {
        let end = std::time::Instant::now() + Duration::from_secs(10);
        while !done() {
            assert!(std::time::Instant::now() < end, "never came: {what}");
            let _ = heard.recv_timeout(Duration::from_millis(100));
        }
    }

    #[test]
    fn a_stick_is_greeted_opened_busy_and_then_safe() {
        let bus = Bus::start();
        let (off, switched_off) = mpsc::channel();
        let service = zbus::blocking::connection::Builder::address(bus.1.as_str()).unwrap()
            .serve_at(ROOT, zbus::fdo::ObjectManager).unwrap()
            .name(UDISKS).unwrap()
            .build().unwrap();
        let (tell, heard) = mpsc::channel();
        let tell = Mutex::new(tell);
        let drives = Drives::open_at(Some(bus.1.clone()), move || { let _ = tell.lock().unwrap().send(()); }).unwrap();
        // told once even with no drive there: what comes next is new
        heard.recv_timeout(Duration::from_secs(10)).expect("the first answer");
        assert!(drives.devices().is_empty() && drives.news().is_empty());

        let server = service.object_server();
        server.at(at("drives/stick"), FakeDrive(off, true)).unwrap();
        server.at(at("block/sdb1"), FakeBlock).unwrap();
        server.at(at("block/sdb1"), FakeFilesystem { mounted: false, busy: true }).unwrap();
        let mut news = Vec::new();
        wait(&heard, "the stick", || { news.extend(drives.news()); !news.is_empty() });
        assert!(matches!(&news[..], [News::Plugged { device }] if device.volumes[0].name == "MUSIC"));

        let stick = drives.devices().remove(0);
        drives.ask(Ask::Open(stick.volumes[0].id.clone()));
        news.clear();
        wait(&heard, "its files", || { news.extend(drives.news()); !news.is_empty() });
        assert_eq!(news, [News::Open { path: "/nowhere/MUSIC".into() }]);
        wait(&heard, "it to be mounted", || !drives.devices()[0].volumes[0].path.is_empty());

        // a file in use, then a drive that will not let go: not safe, not off
        for (safe, count) in [(false, 0), (false, 0), (true, 1)] {
            news.clear();
            drives.ask(Ask::Eject(stick.id.clone()));
            wait(&heard, "the answer", || { news.extend(drives.news()); !news.is_empty() });
            assert_eq!(matches!(news[0], News::Safe { .. }), safe, "{news:?}");
            assert_eq!(switched_off.try_iter().count(), count);
        }

        // closed: the host is gone and must not be called
        while heard.recv_timeout(Duration::from_millis(500)).is_ok() {}
        drop(drives);
        server.remove::<FakeFilesystem, _>(at("block/sdb1")).unwrap();
        assert!(matches!(heard.recv_timeout(Duration::from_millis(800)), Err(mpsc::RecvTimeoutError::Disconnected)));
    }
}
