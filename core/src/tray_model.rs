//! What a tray icon and its menu look like, read from the values programs
//! send (org.kde.StatusNotifierItem, com.canonical.dbusmenu). No D-Bus calls
//! here. Nothing a program sends is trusted: sizes are checked, depth is
//! limited, and what cannot be read is left out.

use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use zbus::zvariant::{OwnedValue, Value};

pub type Properties = HashMap<String, OwnedValue>;

/// The picture is drawn at 16 to 32 px; twice that for a scaled screen.
const PICTURE: i32 = 64;
const LARGEST_PICTURE: i32 = 1024;
const MOST_ROWS: usize = 500;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Picture {
    pub width: i32,
    pub height: i32,
    /// ARGB, 8 bits each, in that order; base64
    pub argb: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    /// bus name and object path: what the calls of this library take
    pub key: String,
    /// the program's own name for its icon, the same at every start
    pub id: String,
    pub title: String,
    pub tooltip: String,
    pub attention: bool,
    pub passive: bool,
    /// an icon of the theme, or the path of a file
    pub icon: String,
    pub picture: Option<Picture>,
    pub has_menu: bool,
    /// a click opens the menu too
    pub menu_only: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Row {
    pub id: i32,
    pub text: String,
    pub separator: bool,
    pub enabled: bool,
    /// "", "checkmark" or "radio"
    pub toggle: String,
    pub checked: bool,
    pub icon: String,
    pub submenu: bool,
}

fn inner<'a, 'v>(value: &'a Value<'v>) -> &'a Value<'v> {
    match value {
        Value::Value(v) => inner(v),
        v => v,
    }
}

fn text(p: &Properties, name: &str) -> String {
    match p.get(name).map(|v| inner(v)) {
        Some(Value::Str(s)) => s.to_string(),
        Some(Value::ObjectPath(s)) => s.to_string(),
        _ => String::new(),
    }
}

fn flag(p: &Properties, name: &str, missing: bool) -> bool {
    match p.get(name).map(|v| inner(v)) {
        Some(Value::Bool(b)) => *b,
        _ => missing,
    }
}

pub fn menu_path(p: &Properties) -> Option<String> {
    // "/NO_DBUSMENU" is what some programs send for "none"
    Some(text(p, "Menu")).filter(|m| m.len() > 1 && m.starts_with('/') && m != "/NO_DBUSMENU")
}

pub fn item(key: &str, p: &Properties) -> Item {
    let attention = text(p, "Status") == "NeedsAttention";
    let theme = text(p, "IconThemePath");
    let named = |name: &str| {
        let icon = text(p, name);
        known_icon(&theme, &icon).map_or(icon, |f| f.to_string_lossy().into_owned())
    };
    let mut icon = String::new();
    let mut picture = None;
    if attention {
        icon = named("AttentionIconName");
        picture = p.get("AttentionIconPixmap").and_then(|v| best_picture(v));
    }
    if icon.is_empty() && picture.is_none() {
        icon = named("IconName");
        picture = p.get("IconPixmap").and_then(|v| best_picture(v));
    }
    let id = text(p, "Id");
    // old programs (and Windows ones) come with the number of a window as id
    let named = if id.bytes().all(|c| c.is_ascii_digit()) { String::new() } else { id.clone() };
    let title = Some(text(p, "Title")).filter(|t| !t.trim().is_empty()).unwrap_or(named);
    let tooltip = Some(tooltip(p)).filter(|t| !t.is_empty()).unwrap_or_else(|| title.clone());
    let has_menu = menu_path(p).is_some();
    Item {
        key: key.to_owned(),
        id,
        title,
        tooltip,
        attention,
        passive: text(p, "Status") == "Passive",
        icon,
        picture,
        has_menu,
        menu_only: has_menu && flag(p, "ItemIsMenu", false),
    }
}

/// The tooltip is (icon name, pictures, title, text): the title, plain.
fn tooltip(p: &Properties) -> String {
    let Some(Value::Structure(s)) = p.get("ToolTip").map(|v| inner(v)) else { return String::new() };
    match s.fields().get(2).map(inner) {
        Some(Value::Str(title)) => title.trim().to_owned(),
        _ => String::new(),
    }
}

/// The smallest picture that is large enough, or the largest there is.
fn best_picture(value: &Value) -> Option<Picture> {
    let Value::Array(list) = inner(value) else { return None };
    let mut best: Option<(i32, i32, &zbus::zvariant::Array)> = None;
    for entry in list.iter() {
        let Value::Structure(s) = inner(entry) else { continue };
        let [Value::I32(w), Value::I32(h), Value::Array(data)] = s.fields() else { continue };
        let fits = (1..=LARGEST_PICTURE).contains(w) && (1..=LARGEST_PICTURE).contains(h);
        if !fits || data.len() != (*w as usize) * (*h as usize) * 4 {
            continue;
        }
        let better = match best {
            None => true,
            Some((b, ..)) if b < PICTURE => *w > b,
            Some((b, ..)) => *w >= PICTURE && *w < b,
        };
        if better {
            best = Some((*w, *h, data));
        }
    }
    let (width, height, data) = best?;
    let bytes: Vec<u8> = data.iter().map(|v| if let Value::U8(b) = v { *b } else { 0 }).collect();
    Some(Picture { width, height, argb: base64(&bytes) })
}

pub fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for part in bytes.chunks(3) {
        let n = part.iter().fold(0u32, |n, b| n << 8 | u32::from(*b)) << (8 * (3 - part.len()));
        for i in 0..4 {
            let letter = LETTERS[(n >> (18 - 6 * i) & 63) as usize] as char;
            out.push(if i <= part.len() { letter } else { '=' });
        }
    }
    out
}

/// A program's own icon folder: the file for `name`, an SVG first, else the
/// largest one. None for an icon of the theme.
/// As find_icon, without looking again for a file that is still there: some
/// programs change their icon several times a second.
fn known_icon(folder: &str, name: &str) -> Option<PathBuf> {
    static FOUND: std::sync::Mutex<Vec<(String, String, PathBuf)>> = std::sync::Mutex::new(Vec::new());
    let known = |f: &(String, String, PathBuf)| f.0 == folder && f.1 == name;
    let mut found = FOUND.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(at) = found.iter().position(known) {
        if found[at].2.exists() {
            return Some(found[at].2.clone());
        }
        found.remove(at);
    }
    let icon = find_icon(folder, name)?;
    if found.len() >= 100 {
        found.remove(0);
    }
    found.push((folder.into(), name.into(), icon.clone()));
    Some(icon)
}

pub fn find_icon(folder: &str, name: &str) -> Option<PathBuf> {
    if folder.is_empty() || name.is_empty() || name.contains('/') || !Path::new(folder).is_absolute() {
        return None;
    }
    let mut best: Option<(u64, PathBuf)> = None;
    let mut todo = vec![(PathBuf::from(folder), 0)];
    let mut seen = 0;
    while let Some((dir, depth)) = todo.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            seen += 1;
            if seen > 2000 {
                return best.map(|b| b.1);
            }
            let path = entry.path();
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() && depth < 5 {
                todo.push((path, depth + 1));
                continue;
            }
            let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("");
            // the name may hold dots of its own: only the ending goes
            if path.file_stem().and_then(|s| s.to_str()) != Some(name) {
                continue;
            }
            let rank = match extension {
                "svg" | "svgz" => u64::MAX,
                "png" | "xpm" => entry.metadata().map_or(0, |m| m.len()),
                _ => continue,
            };
            if best.as_ref().is_none_or(|b| rank > b.0) {
                best = Some((rank, path));
            }
        }
    }
    best.map(|b| b.1)
}

/// A label as dbusmenu writes it: one underscore marks the key, two are one.
pub fn label(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '_' {
            out.push(c);
        } else if chars.peek() == Some(&'_') {
            out.push('_');
            chars.next();
        }
    }
    out.replace(['\n', '\r'], " ")
}

/// The rows of one level of a menu: (id, properties, children).
pub fn rows(layout: &Value) -> Vec<Row> {
    let Value::Structure(s) = inner(layout) else { return Vec::new() };
    let Some(Value::Array(list)) = s.fields().get(2) else { return Vec::new() };
    let mut out: Vec<Row> = Vec::new();
    for entry in list.iter().take(MOST_ROWS) {
        let Some(row) = row(inner(entry)) else { continue };
        // no line at the top, none twice
        if row.separator && out.last().is_none_or(|r| r.separator) {
            continue;
        }
        out.push(row);
    }
    if out.last().is_some_and(|r| r.separator) {
        out.pop();
    }
    out
}

fn row(entry: &Value) -> Option<Row> {
    let Value::Structure(s) = entry else { return None };
    let Some(Value::I32(id)) = s.fields().first() else { return None };
    let p: Properties = s.fields().get(1)?.try_clone().ok()?.try_into().ok()?;
    if !flag(&p, "visible", true) {
        return None;
    }
    if text(&p, "type") == "separator" {
        return Some(Row { id: *id, separator: true, ..Row::default() });
    }
    let submenu = text(&p, "children-display") == "submenu";
    let toggle = text(&p, "toggle-type");
    Some(Row {
        id: *id,
        text: label(&text(&p, "label")),
        separator: false,
        enabled: flag(&p, "enabled", true),
        checked: matches!(p.get("toggle-state").map(|v| inner(v)), Some(Value::I32(1))),
        toggle: if toggle == "checkmark" || toggle == "radio" { toggle } else { String::new() },
        icon: text(&p, "icon-name"),
        submenu,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::zvariant::StructureBuilder;

    fn owned<'a>(v: impl Into<Value<'a>>) -> OwnedValue {
        v.into().try_to_owned().unwrap()
    }

    fn props(list: Vec<(&str, OwnedValue)>) -> Properties {
        list.into_iter().map(|(k, v)| (k.to_owned(), v)).collect()
    }

    fn entry(id: i32, p: Vec<(&str, OwnedValue)>, children: Vec<Value<'static>>) -> Value<'static> {
        Value::from(StructureBuilder::new().add_field(id).add_field(props(p)).add_field(children).build().unwrap())
    }

    #[test]
    fn a_title_falls_back_to_the_id_and_the_tooltip_to_the_title() {
        let i = item("a", &props(vec![("Id", owned("chat")), ("IconName", owned("chat-icon"))]));
        assert_eq!((i.title.as_str(), i.tooltip.as_str(), i.icon.as_str()), ("chat", "chat", "chat-icon"));
        assert!(!i.has_menu && !i.attention);
    }

    #[test]
    fn a_window_number_is_no_name() {
        let i = item("a", &props(vec![("Id", owned("25165835")), ("Title", owned(""))]));
        assert_eq!((i.id.as_str(), i.title.as_str(), i.tooltip.as_str()), ("25165835", "", ""));
    }

    #[test]
    fn attention_shows_its_own_icon_when_there_is_one() {
        let mut p = props(vec![("Status", owned("NeedsAttention")), ("IconName", owned("calm"))]);
        assert_eq!(item("a", &p).icon, "calm");
        p.insert("AttentionIconName".into(), owned("alert"));
        let i = item("a", &p);
        assert!(i.attention);
        assert_eq!(i.icon, "alert");
    }

    #[test]
    fn a_menu_path_that_means_none_is_none() {
        for (path, there) in [("/MenuBar", true), ("/NO_DBUSMENU", false), ("/", false), ("", false)] {
            assert_eq!(menu_path(&props(vec![("Menu", owned(path))])).is_some(), there, "{path}");
        }
    }

    fn picture(w: i32, h: i32, bytes: usize) -> (i32, i32, Vec<u8>) {
        (w, h, vec![7; bytes])
    }

    #[test]
    fn the_smallest_picture_large_enough_is_used_and_a_wrong_one_never() {
        let list = vec![picture(16, 16, 1024), picture(128, 128, 65536), picture(64, 64, 16384), picture(64, 64, 3)];
        assert_eq!(best_picture(&Value::from(list)).unwrap().width, 64);
        let small = vec![picture(16, 16, 1024), picture(22, 22, 1936)];
        assert_eq!(best_picture(&Value::from(small)).unwrap().width, 22);
        let bad = vec![picture(-1, 4, 16), picture(0, 0, 0), picture(i32::MAX, i32::MAX, 4)];
        assert!(best_picture(&Value::from(bad)).is_none());
    }

    #[test]
    fn base64_as_everybody_writes_it() {
        for (plain, coded) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foobar", "Zm9vYmFy")] {
            assert_eq!(base64(plain.as_bytes()), coded);
        }
    }

    #[test]
    fn a_label_loses_its_key_mark() {
        assert_eq!(label("_Quit"), "Quit");
        assert_eq!(label("snake__case _x\ny"), "snake_case x y");
    }

    #[test]
    fn hidden_rows_and_useless_lines_are_left_out() {
        let line = || entry(9, vec![("type", owned("separator"))], vec![]);
        let menu = entry(0, vec![], vec![
            line(),
            entry(1, vec![("label", owned("_Open"))], vec![]),
            line(),
            entry(2, vec![("label", owned("Secret")), ("visible", owned(false))], vec![]),
            line(),
            entry(3, vec![("label", owned("Mute")), ("toggle-type", owned("checkmark")), ("toggle-state", owned(1i32)),
                          ("enabled", owned(false))], vec![]),
            line(),
        ]);
        let r = rows(&menu);
        assert_eq!(r.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(), ["Open", "", "Mute"]);
        assert!(r[2].checked && !r[2].enabled && r[2].toggle == "checkmark");
    }

    #[test]
    fn a_submenu_is_marked_and_a_huge_menu_stops() {
        let inside = entry(99, vec![("label", owned("inside"))], vec![]);
        let more = entry(1, vec![("label", owned("more")), ("children-display", owned("submenu"))], vec![inside]);
        let r = rows(&entry(0, vec![], vec![more]));
        assert!(r.len() == 1 && r[0].submenu);
        let many = (0..2000).map(|i| entry(i, vec![("label", owned("row"))], vec![])).collect();
        assert_eq!(rows(&entry(0, vec![], many)).len(), MOST_ROWS);
    }

    #[test]
    fn a_program_s_own_folder_is_searched_for_its_icon() {
        let dir = std::env::temp_dir().join(format!("raye-tray-{}", std::process::id()));
        let deep = dir.join("hicolor/22x22/apps");
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::write(deep.join("my.app.png"), "x").unwrap();
        let folder = dir.to_str().unwrap();
        assert_eq!(find_icon(folder, "my.app"), Some(deep.join("my.app.png")));
        assert_eq!(find_icon(folder, "my"), None);
        assert_eq!(find_icon(folder, "../my.app"), None);
        assert_eq!(find_icon("", "my.app"), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
