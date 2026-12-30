//! The taskbar's rows, made from labwc's windows. No Wayland and no Qt here,
//! so every rule has a test.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// One window as labwc describes it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Window {
    pub id: String,
    pub app_id: String,
    pub resource_name: String,
    pub title: String,
    pub icon: String,
    pub pid: u32,
    pub active: bool,
    pub minimized: bool,
    pub attention: bool,
    pub skip_taskbar: bool,
    /// Empty: on every desktop.
    pub desktops: Vec<String>,
    /// A dialog's main window.
    pub parent: Option<String>,
    /// Its middle, in the coordinates of the screens.
    pub centre: (i32, i32),
    /// The screen it is on, as Desk::screens has them.
    pub screen: usize,
    /// labwc has sent everything it knows about it.
    pub ready: bool,
}

/// x, y, width, height
pub type Rect = [i32; 4];

/// The screen a point is on, else the nearest one.
fn screen_at(screens: &[Rect], (x, y): (i32, i32)) -> usize {
    let away = |v: i32, from: i32, size: i32| i64::from((from - v).max(v - (from + size - 1)).max(0));
    let distance = |r: &Rect| away(x, r[0], r[2]).pow(2) + away(y, r[1], r[3]).pow(2);
    (0..screens.len()).min_by_key(|&i| distance(&screens[i])).unwrap_or(0)
}

/// The desktop entry a window belongs to, found by the Rust application index.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct App {
    pub id: String,
    pub name: String,
    pub icon: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Query {
    pub pinned: Vec<String>,
    /// One button per app, not per window.
    pub grouped: bool,
    pub show_pins: bool,
    /// Only the windows of this screen; none given: of every screen.
    pub screen: Option<Rect>,
    /// By window id for open windows, by desktop id for pins.
    pub apps: HashMap<String, App>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RowWindow {
    pub id: String,
    pub title: String,
    pub active: bool,
    pub minimized: bool,
    pub pid: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    /// The same for as long as the button stands for the same thing.
    pub key: String,
    pub title: String,
    pub app_name: String,
    pub app_id: String,
    pub desktop_id: String,
    pub icon: String,
    pub launcher: bool,
    pub pinned: bool,
    pub active: bool,
    pub minimized: bool,
    pub attention: bool,
    pub windows: Vec<RowWindow>,
}

const NO_ICON: &str = "application-x-executable";

fn app_key(desktop_id: &str) -> String {
    desktop_id.strip_suffix(".desktop").unwrap_or(desktop_id).to_lowercase()
}

/// labwc's windows and what the taskbar remembers about them.
#[derive(Debug, Default)]
pub struct Desk {
    windows: HashMap<String, Window>,
    order: HashMap<String, u64>,
    next: u64,
    pub current_desktop: String,
    pub showing_desktop: bool,
    screens: Vec<Rect>,
}

impl Desk {
    pub fn window_mut(&mut self, id: &str) -> &mut Window {
        if !self.order.contains_key(id) {
            self.order.insert(id.to_owned(), self.next);
            self.next += 1;
        }
        self.windows
            .entry(id.to_owned())
            .or_insert_with(|| Window { id: id.to_owned(), ..Window::default() })
    }

    pub fn remove(&mut self, id: &str) {
        self.windows.remove(id);
        self.order.remove(id);
    }

    /// The window that has the keys.
    pub fn front(&self) -> Option<&Window> {
        self.windows.values().find(|w| w.active && w.ready)
    }

    pub fn window(&self, id: &str) -> Option<&Window> {
        self.windows.get(id)
    }

    /// The main window a dialog belongs to; itself when it has none, or none
    /// with a button (a tray app's hidden window, one on another desktop).
    pub(crate) fn main_of<'a>(&'a self, window: &'a Window) -> &'a Window {
        let mut seen = HashSet::from([window.id.as_str()]);
        let mut at = window;
        while let Some(parent) = at.parent.as_ref().and_then(|p| self.windows.get(p)) {
            if !seen.insert(&parent.id) || !parent.ready || parent.skip_taskbar || !self.is_here(parent) {
                break;
            }
            at = parent;
        }
        at
    }

    pub fn set_screens(&mut self, screens: Vec<Rect>) {
        self.screens = screens;
        for w in self.windows.values_mut() {
            w.screen = screen_at(&self.screens, w.centre);
        }
    }

    /// True when it went to another screen: the only thing about a window's
    /// place a taskbar shows, and it comes at every frame of a move.
    pub fn place(&mut self, id: &str, centre: (i32, i32)) -> bool {
        let screen = screen_at(&self.screens, centre);
        let w = self.window_mut(id);
        w.centre = centre;
        std::mem::replace(&mut w.screen, screen) != screen
    }

    fn is_here(&self, window: &Window) -> bool {
        window.desktops.is_empty() || self.current_desktop.is_empty() || window.desktops.contains(&self.current_desktop)
    }

    fn position(&self, id: &str) -> u64 {
        self.order.get(id).copied().unwrap_or(u64::MAX)
    }

    /// The windows with a button, in the order they opened. A dialog has none:
    /// its main window shows its focus and its call for attention.
    pub fn shown(&self) -> Vec<Window> {
        let mut main: HashMap<&str, Window> = HashMap::new();
        for w in self.windows.values().filter(|w| w.ready) {
            if self.main_of(w).id == w.id && !w.skip_taskbar && self.is_here(w) {
                main.insert(&w.id, w.clone());
            }
        }
        for w in self.windows.values().filter(|w| w.ready) {
            if let Some(owner) = main.get_mut(self.main_of(w).id.as_str()) {
                owner.active |= w.active;
                owner.attention |= w.attention;
            }
        }
        let mut out: Vec<Window> = main.into_values().collect();
        out.sort_by_key(|w| self.position(&w.id));
        out
    }

    pub fn rows(&self, query: &Query) -> Vec<Row> {
        let mut groups: Vec<Group> = Vec::new();
        let mut by_key: HashMap<String, usize> = HashMap::new();
        if query.show_pins {
            for id in &query.pinned {
                let key = app_key(id);
                // the pin of an app that is not installed is not shown
                let Some(app) = query.apps.get(id).filter(|a| !a.id.is_empty()) else { continue };
                if key.is_empty() || by_key.contains_key(&key) {
                    continue;
                }
                by_key.insert(key.clone(), groups.len());
                groups.push(Group { key, app: app.clone(), pinned: true, class: String::new(), windows: Vec::new() });
            }
        }
        // a screen just unplugged is no reason to hide every window
        let screen = query.screen.and_then(|s| self.screens.iter().position(|r| *r == s));
        for w in self.shown().into_iter().filter(|w| screen.is_none_or(|s| w.screen == s)) {
            let app = query.apps.get(&w.id).cloned().unwrap_or_default();
            let key = match (app.id.as_str(), w.app_id.as_str()) {
                ("", "") => w.id.clone(),
                ("", class) => class.to_lowercase(),
                (id, _) => app_key(id),
            };
            let at = *by_key.entry(key.clone()).or_insert_with(|| {
                groups.push(Group { key, app, pinned: false, class: w.app_id.clone(), windows: Vec::new() });
                groups.len() - 1
            });
            groups[at].windows.push(w);
        }
        groups.into_iter().flat_map(|g| g.into_rows(query.grouped)).collect()
    }

    /// A button dragged from one place to another. Gives the pins in their new
    /// order; the other apps keep theirs for the rest of the session.
    pub fn move_row(&mut self, query: &Query, from: usize, to: usize) -> Vec<String> {
        let mut rows = self.rows(query);
        if from >= rows.len() || to >= rows.len() || from == to {
            return query.pinned.clone();
        }
        let moved = rows.remove(from);
        rows.insert(to, moved);
        for id in rows.iter().flat_map(|r| &r.windows).map(|w| &w.id) {
            self.order.insert(id.clone(), self.next);
            self.next += 1;
        }
        let mut pins: Vec<String> = Vec::new();
        for row in rows.iter().filter(|r| r.pinned) {
            if !pins.contains(&row.desktop_id) {
                pins.push(row.desktop_id.clone());
            }
        }
        // a pin that is not on show (its app is not installed now) is kept
        let hidden = query.pinned.iter().filter(|id| !pins.iter().any(|p| app_key(p) == app_key(id)));
        let hidden: Vec<String> = hidden.cloned().collect();
        pins.extend(hidden);
        pins
    }
}

struct Group {
    key: String,
    app: App,
    pinned: bool,
    class: String,
    windows: Vec<Window>,
}

impl Group {
    fn into_rows(self, grouped: bool) -> Vec<Row> {
        if self.windows.is_empty() || grouped {
            return vec![self.row(&self.windows, self.key.clone())];
        }
        self.windows
            .iter()
            .map(|w| self.row(std::slice::from_ref(w), format!("{}|{}", self.key, w.id)))
            .collect()
    }

    fn row(&self, windows: &[Window], key: String) -> Row {
        let first = |a: &str, b: &str| if a.is_empty() { b.to_owned() } else { a.to_owned() };
        let app_name = first(&self.app.name, &self.class);
        let title = match windows {
            [one] => first(&one.title, &app_name),
            _ => app_name.clone(),
        };
        let own_icon = windows.first().map_or("", |w| w.icon.as_str());
        Row {
            key,
            title,
            app_id: first(self.app.id.strip_suffix(".desktop").unwrap_or(&self.app.id), &self.class),
            desktop_id: self.app.id.clone(),
            icon: first(&first(&self.app.icon, own_icon), NO_ICON),
            app_name,
            launcher: windows.is_empty(),
            pinned: self.pinned,
            active: windows.iter().any(|w| w.active),
            minimized: !windows.is_empty() && windows.iter().all(|w| w.minimized),
            attention: windows.iter().any(|w| w.attention),
            windows: windows
                .iter()
                .map(|w| RowWindow {
                    id: w.id.clone(),
                    title: w.title.clone(),
                    active: w.active,
                    minimized: w.minimized,
                    pid: w.pid,
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn desk(windows: &[(&str, &str)]) -> Desk {
        let mut d = Desk::default();
        for (id, class) in windows {
            let w = d.window_mut(id);
            w.app_id = (*class).into();
            w.title = format!("title {id}");
            w.ready = true;
        }
        d
    }

    fn app(id: &str) -> App {
        App { id: format!("{id}.desktop"), name: id.to_uppercase(), icon: format!("icon-{id}") }
    }

    fn query(pins: &[&str], windows: &[(&str, &str)]) -> Query {
        let pinned: Vec<String> = pins.iter().map(|p| format!("{p}.desktop")).collect();
        let mut apps: HashMap<String, App> = pins.iter().map(|p| (format!("{p}.desktop"), app(p))).collect();
        apps.extend(windows.iter().map(|(id, class)| ((*id).to_owned(), app(class))));
        Query { pinned, grouped: true, show_pins: true, apps, ..Query::default() }
    }

    fn keys(rows: &[Row]) -> Vec<&str> {
        rows.iter().map(|r| r.key.as_str()).collect()
    }

    #[test]
    fn pins_come_first_and_keep_their_place_when_the_app_opens() {
        let w = [("1", "term"), ("2", "files")];
        let rows = desk(&w).rows(&query(&["files", "web"], &w));
        assert_eq!(keys(&rows), ["files", "web", "term"]);
        assert!(!rows[0].launcher && rows[0].pinned);
        assert!(rows[1].launcher);
    }

    #[test]
    fn windows_of_an_app_share_a_button_only_when_grouped() {
        let w = [("1", "files"), ("2", "term"), ("3", "files")];
        let mut q = query(&[], &w);
        let rows = desk(&w).rows(&q);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].windows.len(), 2);
        assert_eq!(rows[0].title, "FILES");
        q.grouped = false;
        let rows = desk(&w).rows(&q);
        assert_eq!(keys(&rows), ["files|1", "files|3", "term|2"]);
        assert_eq!(rows[1].title, "title 3");
    }

    #[test]
    fn a_dialog_has_no_button_but_its_window_shows_its_focus() {
        let w = [("1", "files"), ("2", "files")];
        let mut d = desk(&w);
        d.window_mut("2").parent = Some("1".into());
        d.window_mut("2").active = true;
        let rows = d.rows(&query(&[], &w));
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].windows.len(), 1);
        assert!(rows[0].active);
    }

    #[test]
    fn a_dialog_of_a_hidden_window_has_its_own_button() {
        let w = [("1", "chat"), ("2", "chat")];
        let mut d = desk(&w);
        d.window_mut("1").skip_taskbar = true;
        d.window_mut("2").parent = Some("1".into());
        let rows = d.rows(&query(&[], &w));
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].windows[0].id, "2");
    }

    #[test]
    fn parents_in_a_circle_do_not_hang() {
        let mut d = desk(&[("1", "a"), ("2", "a")]);
        d.window_mut("1").parent = Some("2".into());
        d.window_mut("2").parent = Some("1".into());
        d.shown();
    }

    #[test]
    fn only_the_windows_of_the_desktop_in_use_show() {
        let w = [("1", "a"), ("2", "b"), ("3", "c")];
        let mut d = desk(&w);
        d.current_desktop = "one".into();
        d.window_mut("1").desktops = vec!["one".into()];
        d.window_mut("2").desktops = vec!["two".into()];
        assert_eq!(keys(&d.rows(&query(&[], &w))), ["a", "c"]);
    }

    #[test]
    fn a_taskbar_can_show_the_windows_of_its_screen_only() {
        let w = [("1", "a"), ("2", "b"), ("3", "c")];
        let (left, right) = ([0, 0, 1280, 800], [1280, 0, 1920, 1080]);
        let mut d = desk(&w);
        d.place("2", (1500, 300)); // before the screens are known
        d.set_screens(vec![left, right]);
        assert!(!d.place("1", (100, 100)));
        assert!(d.place("3", (4000, 500))); // past every screen: the nearest
        let mut q = query(&["web"], &w);
        assert_eq!(keys(&d.rows(&q)), ["web", "a", "b", "c"]);
        q.screen = Some(right);
        assert_eq!(keys(&d.rows(&q)), ["web", "b", "c"]);
        assert!(d.place("2", (1279, 300)) && !d.place("2", (1200, 300)));
        assert_eq!(keys(&d.rows(&q)), ["web", "c"]);
        q.screen = Some([9, 9, 9, 9]);
        assert_eq!(keys(&d.rows(&q)), ["web", "a", "b", "c"]);
    }

    #[test]
    fn a_window_the_compositor_hides_or_has_not_finished_describing_is_left_out() {
        let w = [("1", "a"), ("2", "b")];
        let mut d = desk(&w);
        d.window_mut("1").skip_taskbar = true;
        d.window_mut("2").ready = false;
        assert!(d.rows(&query(&[], &w)).is_empty());
    }

    #[test]
    fn a_pin_without_its_app_is_hidden_but_survives_a_move() {
        let w = [("1", "term")];
        let mut q = query(&["files", "gone", "web"], &w);
        q.apps.insert("gone.desktop".into(), App::default());
        let mut d = desk(&w);
        assert_eq!(keys(&d.rows(&q)), ["files", "web", "term"]);
        assert_eq!(d.move_row(&q, 0, 1), ["web.desktop", "files.desktop", "gone.desktop"]);
    }

    #[test]
    fn a_moved_window_stays_where_it_was_put() {
        let w = [("1", "a"), ("2", "b"), ("3", "c")];
        let mut d = desk(&w);
        let q = query(&[], &w);
        d.move_row(&q, 2, 0);
        assert_eq!(keys(&d.rows(&q)), ["c", "a", "b"]);
        assert!(d.move_row(&q, 9, 0).is_empty());
    }

    #[test]
    fn a_window_with_no_desktop_entry_uses_its_class() {
        let d = desk(&[("1", "Weird.App")]);
        let q = Query { grouped: true, show_pins: true, ..Query::default() };
        let rows = d.rows(&q);
        assert_eq!(rows[0].app_name, "Weird.App");
        assert_eq!(rows[0].icon, NO_ICON);
        assert_eq!(rows[0].desktop_id, "");
    }

    #[test]
    fn minimized_means_every_window_of_the_button() {
        let w = [("1", "a"), ("2", "a")];
        let mut d = desk(&w);
        d.window_mut("1").minimized = true;
        assert!(!d.rows(&query(&[], &w))[0].minimized);
        d.window_mut("2").minimized = true;
        assert!(d.rows(&query(&[], &w))[0].minimized);
    }
}
