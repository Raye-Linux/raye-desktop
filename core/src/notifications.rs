//! Native Rust notification store for Raye Desktop: keeps active toasts,
//! notification history, unread count, and Do Not Disturb state without
//! requiring Plasma's LibNotificationManager.

use serde::Serialize;
use std::collections::VecDeque;

const DEFAULT_MAX_ENTRIES: usize = 200;
const DEFAULT_EXPIRE_MS: u64 = 5_000;

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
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
}

impl Notification {
    fn is_toast_active(&self, now_ms: u64) -> bool {
        if self.dismissed {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notify_increments_ids_and_tracks_unread() {
        let mut store = NotificationStore::new(10);
        let id1 = store.notify(0, "mail".into(), "mail".into(), "Hello".into(), "Body".into(), 1, 5000, 100);
        let id2 = store.notify(0, "chat".into(), "chat".into(), "Ping".into(), "".into(), 1, 5000, 200);
        assert_eq!((id1, id2), (1, 2));
        assert_eq!(store.unread_count(), 2);
        store.mark_read(id1);
        assert_eq!(store.unread_count(), 1);
    }

    #[test]
    fn replaces_id_updates_in_place_without_growing_history() {
        let mut store = NotificationStore::new(10);
        let id = store.notify(0, "dl".into(), "dl".into(), "50%".into(), "".into(), 1, 5000, 100);
        let same = store.notify(id, "dl".into(), "dl".into(), "100%".into(), "Done".into(), 1, 5000, 200);
        assert_eq!(same, id);
        assert_eq!(store.history().len(), 1);
        assert_eq!(store.history()[0].summary, "100%");
    }

    #[test]
    fn dnd_suppresses_normal_toasts_but_keeps_history_and_critical_toasts() {
        let mut store = NotificationStore::new(10);
        store.do_not_disturb = true;
        store.notify(0, "chat".into(), "".into(), "Normal".into(), "".into(), 1, 5000, 1000);
        store.notify(0, "battery".into(), "".into(), "Critical".into(), "".into(), 2, 5000, 1000);
        assert_eq!(store.history().len(), 2);
        assert_eq!(store.unread_count(), 2);
        let toasts = store.active_toasts(2000);
        assert_eq!(toasts.len(), 1);
        assert_eq!(toasts[0].summary, "Critical");
    }

    #[test]
    fn active_toasts_respects_expiration_and_persistent_zero_timeout() {
        let mut store = NotificationStore::new(10);
        store.notify(0, "a".into(), "".into(), "Short".into(), "".into(), 1, 1000, 100);
        store.notify(0, "b".into(), "".into(), "Sticky".into(), "".into(), 1, 0, 100);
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
}
