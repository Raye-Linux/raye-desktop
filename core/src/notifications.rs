//! Native Rust notification store for Raye Desktop: keeps active toasts,
//! notification history, unread count, and Do Not Disturb state.

use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

const DEFAULT_MAX_ENTRIES: usize = 200;
const DEFAULT_EXPIRE_MS: u64 = 5_000;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Notification {
    pub id: u32,
    pub app_name: String,
    pub app_icon: String,
    pub summary: String,
    pub body: String,
    pub urgency: u8,
    pub expire_ms: i32,
    pub read: bool,
    pub dismissed: bool,
    pub created_ms: u64,
    pub actions: Vec<String>,
    pub expired: bool,
    pub transient: bool,
    pub resident: bool,
}

impl Notification {
    fn is_toast_active(&self, now_ms: u64) -> bool {
        if self.dismissed || self.expired {
            return false;
        }
        if self.expire_ms == 0 {
            return true;
        }
        let ttl = if self.expire_ms < 0 {
            DEFAULT_EXPIRE_MS
        } else {
            self.expire_ms as u64
        };
        now_ms.saturating_sub(self.created_ms) < ttl
    }
}

pub struct NotificationStore {
    notifications: VecDeque<Notification>,
    next_id: u32,
    max_entries: usize,
    pub do_not_disturb: bool,
}

impl Default for NotificationStore {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_ENTRIES)
    }
}

impl NotificationStore {
    pub fn new(max_entries: usize) -> Self {
        Self {
            notifications: VecDeque::new(),
            next_id: 1,
            max_entries: max_entries.max(1),
            do_not_disturb: false,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn notify(
        &mut self,
        replaces_id: u32,
        app_name: String,
        app_icon: String,
        summary: String,
        body: String,
        urgency: u8,
        expire_ms: i32,
        now_ms: u64,
    ) -> u32 {
        if replaces_id != 0 {
            if let Some(existing) = self.notifications.iter_mut().find(|n| n.id == replaces_id) {
                existing.app_name = app_name;
                existing.app_icon = app_icon;
                existing.summary = summary;
                existing.body = body;
                existing.urgency = urgency;
                existing.expire_ms = expire_ms;
                existing.read = false;
                existing.dismissed = self.do_not_disturb && urgency < 2;
                existing.created_ms = now_ms;
                existing.expired = false;
                existing.actions.clear();
                existing.transient = false;
                existing.resident = false;
                return replaces_id;
            }
        }

        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(1);
        let n = Notification {
            id,
            app_name,
            app_icon,
            summary,
            body,
            urgency,
            expire_ms,
            read: false,
            dismissed: self.do_not_disturb && urgency < 2,
            created_ms: now_ms,
            actions: Vec::new(),
            expired: false,
            transient: false,
            resident: false,
        };
        self.notifications.push_back(n);
        while self.notifications.len() > self.max_entries {
            self.notifications.pop_front();
        }
        id
    }

    pub fn close(&mut self, id: u32) -> bool {
        let before = self.notifications.len();
        self.notifications.retain(|n| n.id != id);
        self.notifications.len() != before
    }

    pub fn mark_read(&mut self, id: u32) {
        if let Some(n) = self.notifications.iter_mut().find(|n| n.id == id) {
            n.read = true;
            n.dismissed = true;
        }
    }

    pub fn clear_all(&mut self) {
        self.notifications.clear();
    }

    pub fn unread_count(&self) -> usize {
        self.notifications.iter().filter(|n| !n.read).count()
    }

    pub fn active_toasts(&self, now_ms: u64) -> Vec<&Notification> {
        if self.do_not_disturb {
            return self
                .notifications
                .iter()
                .filter(|n| n.urgency >= 2 && n.is_toast_active(now_ms))
                .collect();
        }
        self.notifications
            .iter()
            .filter(|n| n.is_toast_active(now_ms))
            .collect()
    }

    pub fn history(&self) -> Vec<Notification> {
        self.notifications.iter().cloned().collect()
    }
}

use async_channel::Sender;
use futures_lite::future;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use zbus::{fdo, object_server::SignalEmitter, zvariant::OwnedValue};

const PATH: &str = "/org/freedesktop/Notifications";
const NAME: &str = "org.freedesktop.Notifications";

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

impl Notification {
    fn deadline(&self) -> Option<u64> {
        if self.expired || self.expire_ms == 0 {
            return None;
        }
        Some(
            self.created_ms
                .saturating_add(u64::try_from(self.expire_ms).unwrap_or(DEFAULT_EXPIRE_MS)),
        )
    }
}

#[derive(Default, Serialize, Deserialize)]
struct History {
    until: u64,
    entries: VecDeque<Notification>,
    next_id: u32,
}

struct State {
    store: NotificationStore,
    until: u64,
    file: PathBuf,
}

impl State {
    fn load(file: PathBuf) -> Self {
        let mut history: History = std::fs::read(&file)
            .ok()
            .and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default();
        // Previous senders and their actions no longer belong to this session.
        for n in &mut history.entries {
            n.expired = true;
            n.actions.clear();
        }
        let until = if history.until > now() {
            history.until
        } else {
            0
        };
        let store = NotificationStore {
            notifications: history.entries,
            next_id: history.next_id.max(1),
            do_not_disturb: until != 0,
            ..Default::default()
        };
        Self { store, until, file }
    }

    fn save(&self) -> std::io::Result<()> {
        use std::os::unix::fs::OpenOptionsExt;
        if let Some(parent) = self.file.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let temp = self
            .file
            .with_extension(format!("{}.tmp", std::process::id()));
        let history = History {
            until: self.until,
            next_id: self.store.next_id,
            entries: self
                .store
                .notifications
                .iter()
                .filter(|n| !n.transient)
                .cloned()
                .collect(),
        };
        let mut out = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&temp)?;
        let result = serde_json::to_writer(&mut out, &history)
            .map_err(std::io::Error::other)
            .and_then(|_| std::fs::rename(&temp, &self.file));
        if result.is_err() {
            let _ = std::fs::remove_file(temp);
        }
        result
    }

    fn deadline(&self) -> Option<u64> {
        self.store
            .notifications
            .iter()
            .filter_map(Notification::deadline)
            .chain((self.until != 0).then_some(self.until))
            .min()
    }
}

enum Command {
    Notify(Notification, Sender<u32>),
    Close(u32),
    Action(u32, String),
    Clear,
    Read,
    Until(u64),
    Tick,
}

struct Server(Sender<Command>);

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl Server {
    fn get_capabilities(&self) -> Vec<&str> {
        vec!["body", "actions", "persistence"]
    }

    #[zbus(out_args("name", "vendor", "version", "spec_version"))]
    fn get_server_information(&self) -> (&str, &str, &str, &str) {
        (
            "Raye Desktop",
            "Raye Linux",
            env!("CARGO_PKG_VERSION"),
            "1.2",
        )
    }

    #[allow(clippy::too_many_arguments)]
    async fn notify(
        &self,
        app_name: String,
        replaces_id: u32,
        app_icon: String,
        summary: String,
        body: String,
        actions: Vec<String>,
        hints: HashMap<String, OwnedValue>,
        expire_timeout: i32,
    ) -> fdo::Result<u32> {
        let urgency = hints
            .get("urgency")
            .and_then(|v| u8::try_from(v).ok())
            .unwrap_or(1)
            .min(2);
        let flag = |key: &str| {
            hints
                .get(key)
                .and_then(|v| bool::try_from(v).ok())
                .unwrap_or(false)
        };
        let n = Notification {
            id: replaces_id,
            app_name,
            app_icon,
            summary,
            body,
            actions,
            urgency,
            expire_ms: expire_timeout,
            read: false,
            dismissed: false,
            created_ms: now(),
            expired: false,
            transient: flag("transient"),
            resident: flag("resident"),
        };
        let (tx, rx) = async_channel::bounded(1);
        self.0
            .send(Command::Notify(n, tx))
            .await
            .map_err(|_| fdo::Error::Failed("Closing".into()))?;
        rx.recv()
            .await
            .map_err(|_| fdo::Error::Failed("Closing".into()))
    }

    async fn close_notification(&self, id: u32) -> fdo::Result<()> {
        self.0
            .send(Command::Close(id))
            .await
            .map_err(|_| fdo::Error::Failed("Closing".into()))
    }

    #[zbus(signal)]
    async fn notification_closed(to: &SignalEmitter<'_>, id: u32, reason: u32) -> zbus::Result<()>;
    #[zbus(signal)]
    async fn action_invoked(to: &SignalEmitter<'_>, id: u32, action_key: &str) -> zbus::Result<()>;
}

#[derive(Clone)]
pub struct Notifications {
    commands: Sender<Command>,
    snapshot: Arc<Mutex<serde_json::Value>>,
}

impl Notifications {
    pub fn open(file: PathBuf, changed: impl Fn() + Send + 'static) -> std::io::Result<Self> {
        let (commands, rx) = async_channel::bounded(128);
        let handle = Self {
            commands,
            snapshot: Default::default(),
        };
        let worker = handle.clone();
        std::thread::Builder::new()
            .name("notifications".into())
            .spawn(move || {
                if let Err(e) = future::block_on(worker.run(file, changed, rx)) {
                    eprintln!("raye-desktop: notifications stopped: {e}");
                }
            })?;
        Ok(handle)
    }

    pub fn snapshot(&self) -> serde_json::Value {
        self.snapshot
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn ask(&self, what: &str, id: u32, value: &str) {
        let cmd = match what {
            "invoke" => Command::Action(id, value.into()),
            "dismiss" => Command::Action(id, String::new()),
            "clear" => Command::Clear,
            "read" => Command::Read,
            "until" => Command::Until(value.parse().unwrap_or_default()),
            _ => return,
        };
        if self.commands.try_send(cmd).is_err() {
            eprintln!("raye-desktop: notification queue unavailable");
        }
    }

    async fn run(
        &self,
        file: PathBuf,
        changed: impl Fn(),
        rx: async_channel::Receiver<Command>,
    ) -> zbus::Result<()> {
        let mut state = State::load(file);
        let bus = zbus::Connection::session().await?;
        bus.object_server()
            .at(PATH, Server(self.commands.clone()))
            .await?;
        bus.request_name_with_flags(NAME, fdo::RequestNameFlags::DoNotQueue.into())
            .await?;
        let emitter = SignalEmitter::new(&bus, PATH)?;
        loop {
            let store = &state.store;
            let mut entries = store.history();
            entries.reverse();
            let toast = store.active_toasts(now()).last().map(|n| n.id);
            *self.snapshot.lock().unwrap_or_else(|e| e.into_inner()) = serde_json::json!({
                "entries":entries, "until":state.until, "unread":store.unread_count(),"toast":toast
            });
            changed();
            let receive = async { rx.recv().await.unwrap_or(Command::Tick) };
            let command = if let Some(deadline) = state.deadline() {
                let delay = Duration::from_millis(deadline.saturating_sub(now()));
                future::or(
                    async {
                        async_io::Timer::after(delay).await;
                        Command::Tick
                    },
                    receive,
                )
                .await
            } else {
                receive.await
            };
            state.apply(command, &emitter).await?;
            if let Err(e) = state.save() {
                eprintln!("raye-desktop: saving notification history: {e}");
            }
        }
    }
}

impl State {
    async fn apply(&mut self, command: Command, to: &SignalEmitter<'_>) -> zbus::Result<()> {
        let store = &mut self.store;
        match command {
            Command::Notify(n, reply) => {
                let evicted = store.notifications.front().map(|old| (old.id, old.expired));
                let id = store.notify(
                    n.id,
                    n.app_name,
                    n.app_icon,
                    n.summary,
                    n.body,
                    n.urgency,
                    n.expire_ms,
                    n.created_ms,
                );
                if let Some(entry) = store.notifications.iter_mut().find(|e| e.id == id) {
                    entry.actions = n.actions;
                    entry.transient = n.transient;
                    entry.resident = n.resident;
                }
                let _ = reply.try_send(id);
                if let Some((old, false)) = evicted {
                    if !store.notifications.iter().any(|e| e.id == old) {
                        Server::notification_closed(to, old, 4).await?;
                    }
                }
            }
            Command::Close(id) => self.close(id, 3, to).await?,
            Command::Action(id, key) => {
                let Some(entry) = store.notifications.iter().find(|n| n.id == id) else {
                    return Ok(());
                };
                if !key.is_empty() {
                    if entry.expired
                        || !entry
                            .actions
                            .as_chunks::<2>()
                            .0
                            .iter()
                            .any(|pair| pair[0] == key)
                    {
                        return Ok(());
                    }
                    Server::action_invoked(to, id, &key).await?;
                    if entry.resident {
                        return Ok(());
                    }
                }
                self.close(id, 2, to).await?;
            }
            Command::Clear => {
                for entry in store.notifications.drain(..).filter(|n| !n.expired) {
                    Server::notification_closed(to, entry.id, 2).await?;
                }
            }
            Command::Read => {
                for n in &mut store.notifications {
                    n.read = true;
                    n.dismissed = true;
                }
            }
            Command::Until(until) => {
                self.until = until;
                store.do_not_disturb = until > now();
            }
            Command::Tick => {
                let time = now();
                if self.until <= time {
                    self.until = 0;
                    store.do_not_disturb = false;
                }
                for entry in &mut store.notifications {
                    if entry.deadline().is_some_and(|d| d <= time) {
                        entry.expired = true;
                        entry.actions.clear();
                        Server::notification_closed(to, entry.id, 1).await?;
                    }
                }
                store.notifications.retain(|n| !n.transient || !n.expired);
            }
        }
        Ok(())
    }

    async fn close(&mut self, id: u32, reason: u32, to: &SignalEmitter<'_>) -> zbus::Result<()> {
        let active = self
            .store
            .notifications
            .iter()
            .any(|e| e.id == id && !e.expired);
        if self.store.close(id) && active {
            Server::notification_closed(to, id, reason).await?;
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notify_increments_ids_and_tracks_unread() {
        let mut store = NotificationStore::new(10);
        let id1 = store.notify(
            0,
            "mail".into(),
            "mail".into(),
            "Hello".into(),
            "Body".into(),
            1,
            5000,
            100,
        );
        let id2 = store.notify(
            0,
            "chat".into(),
            "chat".into(),
            "Ping".into(),
            "".into(),
            1,
            5000,
            200,
        );
        assert_eq!((id1, id2), (1, 2));
        assert_eq!(store.unread_count(), 2);
        store.mark_read(id1);
        assert_eq!(store.unread_count(), 1);
    }

    #[test]
    fn replaces_id_updates_in_place_without_growing_history() {
        let mut store = NotificationStore::new(10);
        let id = store.notify(
            0,
            "dl".into(),
            "dl".into(),
            "50%".into(),
            "".into(),
            1,
            5000,
            100,
        );
        let same = store.notify(
            id,
            "dl".into(),
            "dl".into(),
            "100%".into(),
            "Done".into(),
            1,
            5000,
            200,
        );
        assert_eq!(same, id);
        assert_eq!(store.history().len(), 1);
        assert_eq!(store.history()[0].summary, "100%");
    }

    #[test]
    fn dnd_suppresses_normal_toasts_but_keeps_history_and_critical_toasts() {
        let mut store = NotificationStore::new(10);
        store.do_not_disturb = true;
        store.notify(
            0,
            "chat".into(),
            "".into(),
            "Normal".into(),
            "".into(),
            1,
            5000,
            1000,
        );
        store.notify(
            0,
            "battery".into(),
            "".into(),
            "Critical".into(),
            "".into(),
            2,
            5000,
            1000,
        );
        assert_eq!(store.history().len(), 2);
        assert_eq!(store.unread_count(), 2);
        let toasts = store.active_toasts(2000);
        assert_eq!(toasts.len(), 1);
        assert_eq!(toasts[0].summary, "Critical");
    }

    #[test]
    fn active_toasts_respects_expiration_and_persistent_zero_timeout() {
        let mut store = NotificationStore::new(10);
        store.notify(
            0,
            "a".into(),
            "".into(),
            "Short".into(),
            "".into(),
            1,
            1000,
            100,
        );
        store.notify(
            0,
            "b".into(),
            "".into(),
            "Sticky".into(),
            "".into(),
            1,
            0,
            100,
        );
        assert_eq!(store.active_toasts(500).len(), 2);
        let after = store.active_toasts(1200);
        assert_eq!(after.len(), 1);
        assert_eq!(after[0].summary, "Sticky");
    }

    #[test]
    fn max_entries_evicts_oldest_and_close_removes_entry() {
        let mut store = NotificationStore::new(2);
        let id1 = store.notify(0, "1".into(), "".into(), "1".into(), "".into(), 1, 5000, 10);
        let id2 = store.notify(0, "2".into(), "".into(), "2".into(), "".into(), 1, 5000, 20);
        let id3 = store.notify(0, "3".into(), "".into(), "3".into(), "".into(), 1, 5000, 30);
        assert_eq!(store.history().len(), 2);
        assert!(!store.close(id1));
        assert!(store.close(id2));
        assert_eq!(store.history()[0].id, id3);
        store.clear_all();
        assert_eq!(store.unread_count(), 0);
    }
    #[test]
    fn history_is_private_and_never_replays_old_or_transient_toasts() {
        use std::os::unix::fs::PermissionsExt;
        let file = std::env::temp_dir().join(format!("raye-history-{}.json", std::process::id()));
        let mut state = State::load(file.clone());
        state.until = now() + 60_000;
        for title in ["keep", "forget"] {
            state.store.notify(
                0,
                "app".into(),
                "".into(),
                title.into(),
                "".into(),
                1,
                0,
                now(),
            );
        }
        state.store.notifications.back_mut().unwrap().transient = true;
        state.save().unwrap();
        assert_eq!(
            std::fs::metadata(&file).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let restored = State::load(file.clone());
        assert!(restored.store.do_not_disturb);
        assert_eq!(restored.store.unread_count(), 1);
        assert_eq!(restored.store.history()[0].summary, "keep");
        assert!(restored.store.active_toasts(now()).is_empty());
        assert_eq!(restored.store.next_id, 3);
        std::fs::remove_file(file).unwrap();
    }
}
