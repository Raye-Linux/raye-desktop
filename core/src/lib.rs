//! What the Raye desktop shell knows and decides, for its Qt host.
//!
//! The C side is small on purpose: open, ask for the rows, act on a window.
//! Rows and questions travel as JSON, a few hundred bytes when a window
//! changes and nothing in between.

pub mod apps;
pub mod clipboard;
pub mod clips;
pub mod drives;
pub mod icons;
mod keys;
pub mod link;
pub mod notifications;
pub mod model;
pub mod tray;
pub mod tray_model;
mod tray_watcher;

use drives::Drives;
use icons::Icons;
use link::{Action, Link};
use model::Query;
use tray::{Ask, Tray};
use std::ffi::{c_char, c_void, CStr, CString};

type Changed = extern "C" fn(*mut c_void);

struct Host(Changed, *mut c_void);
// SAFETY: the host promises (raye_desktop_core.h) that `changed` may be
// called with `context` from any thread.
unsafe impl Send for Host {}

// SAFETY: as above; the call takes nothing but the context.
unsafe impl Sync for Host {}

impl Host {
    fn tell(&self) {
        (self.0)(self.1)
    }
}

/// # Safety
/// `text` is null or a NUL-terminated string.
unsafe fn read<'a>(text: *const c_char) -> &'a str {
    if text.is_null() {
        return "";
    }
    CStr::from_ptr(text).to_str().unwrap_or("")
}

fn give(value: &impl serde::Serialize) -> *mut c_char {
    let json = serde_json::to_string(value).unwrap_or_else(|_| "null".into());
    CString::new(json).unwrap_or_default().into_raw()
}

fn query(json: &str) -> Query {
    serde_json::from_str(json).unwrap_or_else(|e| {
        eprintln!("raye-desktop: a question the core cannot read: {e}");
        Query::default()
    })
}

/// Null when the compositor cannot be reached; the reason goes to stderr.
#[no_mangle]
pub extern "C" fn raye_core_open(changed: Changed, context: *mut c_void) -> *mut Link {
    let host = Host(changed, context);
    match Link::open(move || host.tell()) {
        Ok(link) => Box::into_raw(Box::new(link)),
        Err(e) => {
            eprintln!("raye-desktop: {e}");
            std::ptr::null_mut()
        }
    }
}

/// # Safety
/// `link` comes from raye_core_open. Free the answer with raye_core_free.
#[no_mangle]
pub unsafe extern "C" fn raye_core_windows(link: *const Link) -> *mut c_char {
    let Some(link) = link.as_ref() else { return give(&()) };
    let list: Vec<_> = link.with_desk(|d| {
        d.shown().into_iter().map(|w| [w.id, w.app_id, w.resource_name]).collect()
    });
    give(&list)
}

/// # Safety
/// `link` comes from raye_core_open, `question` is a NUL-terminated string.
/// Free the answer with raye_core_free.
#[no_mangle]
pub unsafe extern "C" fn raye_core_rows(link: *const Link, question: *const c_char) -> *mut c_char {
    let Some(link) = link.as_ref() else { return give(&()) };
    let q = query(read(question));
    give(&link.with_desk(|d| d.rows(&q)))
}

/// Moves a row and gives the pins in their new order.
///
/// # Safety
/// As raye_core_rows.
#[no_mangle]
pub unsafe extern "C" fn raye_core_move(link: *const Link, question: *const c_char, from: u32, to: u32) -> *mut c_char {
    let Some(link) = link.as_ref() else { return give(&()) };
    let q = query(read(question));
    give(&link.with_desk(|d| d.move_row(&q, from as usize, to as usize)))
}

/// The screens, as a list of [x, y, width, height].
///
/// # Safety
/// As raye_core_rows.
#[no_mangle]
pub unsafe extern "C" fn raye_core_screens(link: *const Link, screens: *const c_char) {
    if let (Some(link), Ok(screens)) = (link.as_ref(), serde_json::from_str(read(screens))) {
        link.with_desk(|d| d.set_screens(screens));
    }
}

/// action: 0 brings the window up, 1 minimizes it, 2 closes it.
///
/// # Safety
/// `link` comes from raye_core_open, `window` is a NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn raye_core_act(link: *const Link, window: *const c_char, action: u32) {
    let action = match action {
        0 => Action::Activate,
        1 => Action::Minimize,
        2 => Action::Close,
        _ => return,
    };
    if let Some(link) = link.as_ref() {
        link.act(read(window), action);
    }
}

/// The window that has the keys, null when none has.
///
/// # Safety
/// As raye_core_windows.
#[no_mangle]
pub unsafe extern "C" fn raye_core_front(link: *const Link) -> *mut c_char {
    let Some(link) = link.as_ref() else { return give(&()) };
    give(&link.with_desk(|d| d.front().map(|w| [w.id.clone()])))
}

/// Shows the desktop, or the windows again.
///
/// # Safety
/// `link` comes from raye_core_open.
#[no_mangle]
pub unsafe extern "C" fn raye_core_toggle_desktop(link: *const Link) {
    if let Some(link) = link.as_ref() {
        let on = link.with_desk(|d| d.showing_desktop);
        link.show_desktop(!on);
    }
}

/// False once the compositor's side of the connection is gone; `changed` was called.
///
/// # Safety
/// `link` comes from raye_core_open.
#[no_mangle]
pub unsafe extern "C" fn raye_core_alive(link: *const Link) -> bool {
    link.as_ref().is_some_and(|l| !l.ended())
}

/// The tray, on a D-Bus connection and a thread of its own.
#[no_mangle]
pub extern "C" fn raye_tray_open(changed: Changed, context: *mut c_void) -> *mut Tray {
    let host = Host(changed, context);
    match Tray::open(move || host.tell()) {
        Ok(tray) => Box::into_raw(Box::new(tray)),
        Err(e) => {
            eprintln!("raye-desktop: no tray: {e}");
            std::ptr::null_mut()
        }
    }
}

/// # Safety
/// `tray` comes from raye_tray_open. Free the answer with raye_core_free.
#[no_mangle]
pub unsafe extern "C" fn raye_tray_items(tray: *const Tray) -> *mut c_char {
    let Some(tray) = tray.as_ref() else { return give(&()) };
    give(&tray.items())
}

/// The last menu asked for; its serial tells a new one.
///
/// # Safety
/// As raye_tray_items.
#[no_mangle]
pub unsafe extern "C" fn raye_tray_menu(tray: *const Tray) -> *mut c_char {
    let Some(tray) = tray.as_ref() else { return give(&()) };
    give(&tray.menu())
}

/// what: 0 activate (a, b: where; token: xdg-activation), 1 the second action
/// (a, b), 2 scroll (a: how far), 3 the menu (a: 0 or a submenu's row),
/// 4 click a row (a).
///
/// # Safety
/// `tray` comes from raye_tray_open, `key` and `token` are NUL-terminated.
#[no_mangle]
pub unsafe extern "C" fn raye_tray_ask(tray: *const Tray, what: u32, key: *const c_char, a: i32, b: i32, token: *const c_char) {
    let Some(tray) = tray.as_ref() else { return };
    let key = read(key).to_owned();
    tray.ask(match what {
        0 => Ask::Activate { key, x: a, y: b, token: read(token).to_owned() },
        1 => Ask::Secondary { key, x: a, y: b },
        2 => Ask::Scroll { key, delta: a },
        3 => Ask::Menu { key, parent: a },
        4 => Ask::Click { key, row: a },
        5 => Ask::ContextMenu { key, x: a, y: b },
        _ => return,
    });
}

/// The desktop's icons: `file` is ours, `plasma` the one read the first time.
///
/// # Safety
/// Both are NUL-terminated strings.
#[no_mangle]
pub unsafe extern "C" fn raye_icons_open(file: *const c_char, plasma: *const c_char) -> *mut Icons {
    Box::into_raw(Box::new(Icons::open(read(file).as_ref(), read(plasma).as_ref())))
}

/// `null` for a question that cannot be read.
///
/// # Safety
/// `icons` comes from `raye_icons_open` and is used from one thread.
#[no_mangle]
pub unsafe extern "C" fn raye_icons_ask(icons: *mut Icons, question: *const c_char) -> *mut c_char {
    let Some(icons) = icons.as_mut() else { return give(&()) };
    match serde_json::from_str(read(question)) {
        Ok(question) => give(&icons.ask(question)),
        Err(e) => {
            eprintln!("raye-desktop: a question about icons the core cannot read: {e}");
            give(&())
        }
    }
}

/// The icon an arrow key goes to; `cells` is what a layout answered.
///
/// # Safety
/// `cells` is a NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn raye_icons_next(cells: *const c_char, from: u32, x: i32, y: i32) -> u32 {
    let cells: Vec<Option<icons::Cell>> = serde_json::from_str(read(cells)).unwrap_or_default();
    icons::next(&cells, from as usize, (x, y)) as u32
}

/// The clipboard and its history (Win+V), until the program ends. `settings`:
/// the files to read, the user's last, one a line; `history`: our own file.
///
/// # Safety
/// `link` comes from raye_core_open, both others are NUL-terminated strings.
#[no_mangle]
pub unsafe extern "C" fn raye_clipboard_open(link: *const Link, settings: *const c_char, history: *const c_char) {
    let places = clipboard::Places {
        settings: read(settings).lines().map(Into::into).collect(),
        history: read(history).into(),
    };
    let front: clipboard::Front = match link.as_ref() {
        Some(link) => Box::new(link.front_app()),
        None => Box::new(String::new),
    };
    clipboard::open(places, front);
}

/// # Safety
/// `text` comes from this library and is freed once.
#[no_mangle]
pub unsafe extern "C" fn raye_core_free(text: *mut c_char) {
    if !text.is_null() {
        drop(CString::from_raw(text));
    }
}

/// # Safety
/// `config` is a JSON pair of application directories and locale preferences.
/// The host owns the index and drops it when the application database changes.
#[no_mangle]
pub unsafe extern "C" fn raye_apps_open(config: *const c_char) -> *mut apps::AppIndex {
    let (roots, locales): (Vec<std::path::PathBuf>, Vec<String>) =
        serde_json::from_str(read(config)).unwrap_or_default();
    Box::into_raw(Box::new(apps::AppIndex::scan(&roots, &locales)))
}

/// # Safety
/// `apps` is a live index. `name` is a C string. Free the result with raye_core_free.
#[no_mangle]
pub unsafe extern "C" fn raye_apps_lookup(apps: &apps::AppIndex, name: *const c_char, aliases: bool) -> *mut c_char {
    let name = read(name);
    let entry = if aliases { apps.find_by_app_id(name) } else { apps.by_id(name) };
    give(&entry.map(|e| serde_json::json!({
        "id": e.id, "name": e.name, "icon": e.icon, "path": apps.path(&e.id)
    })))
}

/// # Safety
/// The pointer must come from raye_apps_open and must no longer be in use.
#[no_mangle]
pub unsafe extern "C" fn raye_apps_drop(apps: *mut apps::AppIndex) {
    drop(Box::from_raw(apps));
}

/// # Safety
/// The file is a C string. The callback and context stay valid until exit.
#[no_mangle]
pub unsafe extern "C" fn raye_notifications_open(
    file: *const c_char, changed: Changed, context: *mut c_void,
) -> *mut notifications::Notifications {
    let host = Host(changed, context);
    match notifications::Notifications::open(read(file).into(), move || host.tell()) {
        Ok(server) => Box::into_raw(Box::new(server)),
        Err(e) => {
            eprintln!("raye-desktop: cannot start notifications: {e}");
            std::ptr::null_mut()
        }
    }
}

/// # Safety
/// The handle comes from raye_notifications_open. Free the result with raye_core_free.
#[no_mangle]
pub unsafe extern "C" fn raye_notifications_snapshot(server: *const notifications::Notifications) -> *mut c_char {
    give(&server.as_ref().map(|s| s.snapshot()))
}

/// # Safety
/// The handle comes from raye_notifications_open. Both strings are NUL-terminated.
#[no_mangle]
pub unsafe extern "C" fn raye_notifications_ask(
    server: *const notifications::Notifications, what: *const c_char, id: u32, value: *const c_char,
) {
    if let Some(server) = server.as_ref() {
        server.ask(read(what), id, read(value));
    }
}

/// The removable drives, on a D-Bus connection and a thread of its own.
#[no_mangle]
pub extern "C" fn raye_drives_open(changed: Changed, context: *mut c_void) -> *mut Drives {
    let host = Host(changed, context);
    match Drives::open(move || host.tell()) {
        Ok(drives) => Box::into_raw(Box::new(drives)),
        Err(e) => {
            eprintln!("raye-desktop: no removable drives: {e}");
            std::ptr::null_mut()
        }
    }
}

/// `changed` is not called any more once this is back.
///
/// # Safety
/// `drives` comes from raye_drives_open, or is null, and is not used again.
#[no_mangle]
pub unsafe extern "C" fn raye_drives_close(drives: *mut Drives) {
    if !drives.is_null() {
        drop(Box::from_raw(drives));
    }
}

/// { devices, news }: the news are given once.
///
/// # Safety
/// `drives` comes from raye_drives_open. Free the answer with raye_core_free.
#[no_mangle]
pub unsafe extern "C" fn raye_drives_state(drives: *const Drives) -> *mut c_char {
    let Some(drives) = drives.as_ref() else { return give(&()) };
    give(&serde_json::json!({ "devices": drives.devices(), "news": drives.news() }))
}

/// what: 0 mount a volume, 1 mount it and say where it is, 2 eject a drive.
///
/// # Safety
/// `drives` comes from raye_drives_open, `id` is a NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn raye_drives_ask(drives: *const Drives, what: u32, id: *const c_char) {
    let Some(drives) = drives.as_ref() else { return };
    let id = read(id).to_owned();
    drives.ask(match what {
        0 => drives::Ask::Mount(id),
        1 => drives::Ask::Open(id),
        2 => drives::Ask::Eject(id),
        _ => return,
    });
}
