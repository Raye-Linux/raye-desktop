//! Where the desktop's icons are, and how they show: a small file of our
//! own, filled once from Plasma's settings. The files themselves are never
//! touched here.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Column and row, from the top left.
pub type Cell = (i32, i32);

/// Places kept for files that are not there now, so that one brought back
/// from the trash finds its own again.
const KEPT: usize = 200;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    /// pixels
    pub icon_size: i32,
    pub show_icons: bool,
    pub auto_arrange: bool,
    /// name, size, type or date
    pub sort_by: String,
    pub sort_descending: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options { icon_size: 64, show_icons: true, auto_arrange: false, sort_by: "name".into(), sort_descending: false }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct State {
    options: Options,
    cells: HashMap<String, Cell>,
}

#[derive(Deserialize)]
#[serde(tag = "do", rename_all = "lowercase")]
pub enum Question {
    Options,
    Set { options: Options },
    /// The cell of every icon, in the order given (the sorted order).
    Layout { names: Vec<String>, cols: i32, rows: i32 },
    /// `names` moved together by a number of cells; `all` is on the desktop.
    Move { names: Vec<String>, all: Vec<String>, by: Cell, cols: i32, rows: i32 },
    /// Files about to come, wanted at a cell.
    Expect { names: Vec<String>, at: Cell },
    /// `to` takes the place of `from`, which may still fail to be renamed.
    Rename { from: String, to: String },
    /// Every icon goes back in line, in the sorted order.
    Sort,
}

pub struct Icons {
    file: PathBuf,
    state: State,
}

impl Icons {
    pub fn open(file: &Path, plasma: &Path) -> Icons {
        let state = match std::fs::read_to_string(file) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_else(|e| {
                eprintln!("raye-desktop: {} cannot be read, icons start afresh: {e}", file.display());
                let _ = std::fs::rename(file, file.with_extension("json.bad"));
                State::default()
            }),
            Err(_) => std::fs::read_to_string(plasma).map(|t| from_plasma(&t)).unwrap_or_default(),
        };
        Icons { file: file.into(), state }
    }

    pub fn ask(&mut self, question: Question) -> serde_json::Value {
        let before = self.state.clone();
        let answer = match question {
            Question::Options => return serde_json::json!(self.state.options),
            Question::Set { options } => {
                let sort = options.sort_by != before.options.sort_by || options.sort_descending != before.options.sort_descending;
                self.state.options = Options { icon_size: options.icon_size.clamp(16, 256), ..options };
                if sort {
                    self.state.cells.clear();
                }
                serde_json::json!(self.state.options)
            }
            Question::Layout { names, cols, rows } => serde_json::json!(self.layout(&names, cols, rows)),
            Question::Move { names, all, by, cols, rows } => {
                self.shift(&names, &all, by, cols, rows);
                serde_json::Value::Null
            }
            Question::Expect { names, at } => {
                for name in names {
                    self.state.cells.insert(name, at);
                }
                serde_json::Value::Null
            }
            Question::Rename { from, to } => {
                if let Some(cell) = self.state.cells.get(&from).copied() {
                    self.state.cells.insert(to, cell);
                }
                serde_json::Value::Null
            }
            Question::Sort => {
                self.state.cells.clear();
                serde_json::Value::Null
            }
        };
        if self.state != before {
            self.save();
        }
        answer
    }

    fn layout(&mut self, names: &[String], cols: i32, rows: i32) -> Vec<Cell> {
        if self.state.options.auto_arrange {
            return (0..names.len() as i32).map(|i| in_line(i, rows)).collect();
        }
        let placed = place(names, &self.state.cells, cols, rows);
        if cols < 1 || rows < 1 {
            return placed; // the window has no size yet
        }
        // Only an icon with no place yet gets one for good: on a smaller
        // screen the others move aside and come back with the larger one.
        // One that found its place taken keeps what it got instead.
        for (name, cell) in names.iter().zip(&placed) {
            let kept = self.state.cells.entry(name.clone()).or_insert(*cell);
            if inside(*kept, cols, rows) {
                *kept = *cell;
            }
        }
        if self.state.cells.len() > names.len() + KEPT {
            let here: HashSet<&String> = names.iter().collect();
            self.state.cells.retain(|name, _| here.contains(name));
        }
        placed
    }

    fn shift(&mut self, names: &[String], all: &[String], by: Cell, cols: i32, rows: i32) {
        if self.state.options.auto_arrange || by == (0, 0) {
            return;
        }
        let now: HashMap<&String, Cell> = all.iter().zip(place(all, &self.state.cells, cols, rows)).collect();
        let moving: HashSet<&String> = names.iter().collect();
        let mut taken: HashSet<Cell> = now.iter().filter(|(n, _)| !moving.contains(*n)).map(|(_, c)| *c).collect();
        for name in names {
            let Some(from) = now.get(name) else { continue };
            let wanted = ((from.0 + by.0).clamp(0, cols.max(1) - 1), (from.1 + by.1).clamp(0, rows.max(1) - 1));
            let cell = nearest_free(wanted, &taken, cols, rows);
            taken.insert(cell);
            self.state.cells.insert(name.clone(), cell);
        }
    }

    /// Whole or not at all: a crash or a full disk leaves the old file.
    fn save(&self) {
        let write = || -> std::io::Result<()> {
            if let Some(dir) = self.file.parent() {
                std::fs::create_dir_all(dir)?;
            }
            let new = self.file.with_extension("json.new");
            std::fs::write(&new, serde_json::to_string(&self.state)?)?;
            std::fs::rename(&new, &self.file)
        };
        if let Err(e) = write() {
            eprintln!("raye-desktop: the icons' places are not saved: {e}");
        }
    }
}

/// Top to bottom, then the next column.
fn in_line(i: i32, rows: i32) -> Cell {
    (i / rows.max(1), i % rows.max(1))
}

fn place(names: &[String], cells: &HashMap<String, Cell>, cols: i32, rows: i32) -> Vec<Cell> {
    let mut taken = HashSet::new();
    let mut out: Vec<Option<Cell>> = names
        .iter()
        .map(|name| cells.get(name).copied().filter(|c| inside(*c, cols, rows) && taken.insert(*c)))
        .collect();
    // those whose place is off this screen or taken, then those with none
    for (cell, name) in out.iter_mut().zip(names) {
        if let (None, Some(wanted)) = (&cell, cells.get(name)) {
            let free = nearest_free(*wanted, &taken, cols, rows);
            taken.insert(free);
            *cell = Some(free);
        }
    }
    let mut next = 0;
    out.into_iter()
        .map(|cell| {
            cell.unwrap_or_else(|| {
                while !taken.insert(in_line(next, rows)) {
                    next += 1;
                }
                in_line(next, rows)
            })
        })
        .collect()
}

fn inside(cell: Cell, cols: i32, rows: i32) -> bool {
    (0..cols).contains(&cell.0) && (0..rows).contains(&cell.1)
}

fn nearest_free(wanted: Cell, taken: &HashSet<Cell>, cols: i32, rows: i32) -> Cell {
    (0..cols)
        .flat_map(|c| (0..rows).map(move |r| (c, r)))
        .filter(|c| !taken.contains(c))
        .min_by_key(|c| ((c.0 - wanted.0).pow(2) + (c.1 - wanted.1).pow(2), *c))
        // a full screen: on past its edge, never one on top of the other
        .unwrap_or_else(|| (0..).map(|i| in_line(i, rows)).find(|c| !taken.contains(c)).unwrap_or(wanted))
}

/// The icon an arrow key goes to: the closest one on that side, straight
/// ahead before aside.
pub fn next(cells: &[Cell], from: usize, step: Cell) -> usize {
    let Some(at) = cells.get(from) else { return if cells.is_empty() { from } else { 0 } };
    cells
        .iter()
        .enumerate()
        .filter_map(|(i, c)| {
            let (x, y) = (c.0 - at.0, c.1 - at.1);
            let ahead = x * step.0 + y * step.1;
            let aside = (x * step.1).abs() + (y * step.0).abs();
            (ahead > 0).then_some((ahead + aside * 3, i))
        })
        .min()
        .map_or(from, |(_, i)| i)
}

/// The icons' size, order and places from Plasma's desktop on the first screen.
fn from_plasma(text: &str) -> State {
    let mut groups: HashMap<&str, HashMap<&str, &str>> = HashMap::new();
    let mut group = "";
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') && line.ends_with(']') {
            group = line;
        } else if let Some((key, value)) = line.split_once('=') {
            groups.entry(group).or_default().insert(key.trim(), value.trim());
        }
    }
    // the desktops of screen 0, in the file's numbering
    let Some(desktop) = groups
        .iter()
        .filter(|(g, v)| {
            g.matches('[').count() == 2
                && g.starts_with("[Containments][")
                && v.get("plugin") == Some(&"org.kde.plasma.folder")
                && v.get("lastScreen") == Some(&"0")
        })
        .map(|(g, _)| *g)
        .min()
    else {
        return State::default();
    };
    let empty = HashMap::new();
    let general = groups.get(format!("{desktop}[General]").as_str()).unwrap_or(&empty);
    let number = |key: &str, default: usize| general.get(key).and_then(|v| v.parse().ok()).unwrap_or(default);

    let mut state = State::default();
    state.options.icon_size = [22, 32, 48, 64, 96, 128, 256].get(number("iconSize", 3)).copied().unwrap_or(64);
    state.options.sort_by = match number("sortMode", 0) {
        1 => "size",
        2 => "date",
        6 => "type",
        _ => "name",
    }
    .into();
    state.options.sort_descending = general.get("sortDesc") == Some(&"true");
    let by_column = number("arrangement", 0) == 1;
    // KConfig writes a backslash twice
    let positions = general.get("positions").map(|p| p.replace("\\\\", "\\")).unwrap_or_default();
    let sizes: HashMap<String, Vec<String>> = serde_json::from_str(&positions).unwrap_or_default();
    let last = general.get("lastResolution").and_then(|r| sizes.get(*r));
    if let Some(list) = last.or_else(|| sizes.iter().min_by_key(|(size, _)| size.as_str()).map(|(_, l)| l)) {
        for icon in list.get(2..).unwrap_or_default().chunks_exact(3) {
            let (Ok(stripe), Ok(pos)) = (icon[1].parse::<i32>(), icon[2].parse::<i32>()) else { continue };
            let name = icon[0].rsplit('/').next().unwrap_or_default();
            if !name.is_empty() && (0..1000).contains(&stripe) && (0..1000).contains(&pos) {
                state.cells.insert(name.into(), if by_column { (stripe, pos) } else { (pos, stripe) });
            }
        }
    }
    state
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|n| n.to_string()).collect()
    }

    struct Folder(PathBuf);
    impl Folder {
        fn new(name: &str) -> Folder {
            let dir = std::env::temp_dir().join(format!("raye-icons-{}-{name}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            Folder(dir)
        }
        fn open(&self) -> Icons {
            Icons::open(&self.0.join("icons.json"), &self.0.join("plasma"))
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn new_icons_fill_the_columns_and_keep_their_place() {
        let dir = Folder::new("fill");
        let mut icons = dir.open();
        assert_eq!(icons.layout(&names(&["a", "b", "c"]), 4, 2), [(0, 0), (0, 1), (1, 0)]);
        // "a" goes away: the others stay, a new one takes the gap
        assert_eq!(icons.layout(&names(&["b", "c", "d"]), 4, 2), [(0, 1), (1, 0), (0, 0)]);
    }

    #[test]
    fn a_smaller_screen_does_not_lose_places() {
        let dir = Folder::new("small");
        let mut icons = dir.open();
        icons.ask(Question::Expect { names: names(&["a"]), at: (9, 5) });
        assert_eq!(icons.layout(&names(&["a", "b"]), 3, 3), [(2, 2), (0, 0)]);
        assert_eq!(icons.layout(&names(&["a", "b"]), 12, 8), [(9, 5), (0, 0)]);
    }

    #[test]
    fn a_group_moves_together_and_never_covers_another() {
        let dir = Folder::new("move");
        let mut icons = dir.open();
        let all = names(&["a", "b", "c"]);
        icons.layout(&all, 5, 3);
        icons.ask(Question::Move { names: names(&["a", "b"]), all: all.clone(), by: (2, 0), cols: 5, rows: 3 });
        assert_eq!(icons.layout(&all, 5, 3), [(2, 0), (2, 1), (0, 2)]);
        icons.ask(Question::Move { names: names(&["c"]), all: all.clone(), by: (2, -1), cols: 5, rows: 3 });
        let cells = icons.layout(&all, 5, 3);
        assert_eq!(cells.iter().collect::<HashSet<_>>().len(), 3);
        // a move past the edge stops at it
        icons.ask(Question::Move { names: names(&["a"]), all: all.clone(), by: (90, 90), cols: 5, rows: 3 });
        assert_eq!(icons.layout(&all, 5, 3)[0], (4, 2));
    }

    #[test]
    fn more_icons_than_places_never_overlap() {
        let dir = Folder::new("full");
        let mut icons = dir.open();
        let all: Vec<String> = (0..20).map(|i| format!("f{i}")).collect();
        assert_eq!(icons.layout(&all, 3, 3).iter().collect::<HashSet<_>>().len(), 20);
        icons.ask(Question::Expect { names: names(&["new"]), at: (1, 1) });
        let more: Vec<String> = all.into_iter().chain(names(&["new"])).collect();
        assert_eq!(icons.layout(&more, 3, 3).iter().collect::<HashSet<_>>().len(), 21);
        // a window with no size yet
        let before = icons.state.clone();
        assert_eq!(icons.layout(&names(&["x", "y"]), 0, 0).len(), 2);
        assert_eq!(icons.state, before);
    }

    #[test]
    fn places_and_options_are_there_the_next_time() {
        let dir = Folder::new("save");
        let mut icons = dir.open();
        icons.ask(Question::Expect { names: names(&["é b.txt"]), at: (3, 1) });
        icons.ask(Question::Rename { from: "é b.txt".into(), to: "c.txt".into() });
        let set = Question::Set { options: Options { icon_size: 48, ..Options::default() } };
        icons.ask(set);
        let mut again = dir.open();
        assert_eq!(again.state.options.icon_size, 48);
        assert_eq!(again.layout(&names(&["c.txt"]), 9, 9), [(3, 1)]);
    }

    #[test]
    fn files_dropped_together_keep_the_places_they_got() {
        let dir = Folder::new("together");
        let mut icons = dir.open();
        icons.ask(Question::Expect { names: names(&["a", "b", "c"]), at: (2, 2) });
        let cells = icons.layout(&names(&["a", "b", "c"]), 6, 6);
        assert_eq!(cells.iter().collect::<HashSet<_>>().len(), 3);
        assert_eq!(icons.layout(&names(&["b", "c"]), 6, 6), cells[1..]);
    }

    #[test]
    fn sorting_puts_the_icons_back_in_line() {
        let dir = Folder::new("sort");
        let mut icons = dir.open();
        icons.ask(Question::Expect { names: names(&["a"]), at: (3, 1) });
        icons.ask(Question::Set { options: Options { sort_by: "size".into(), ..Options::default() } });
        assert_eq!(icons.layout(&names(&["a", "b"]), 9, 9), [(0, 0), (0, 1)]);
    }

    #[test]
    fn a_damaged_file_is_set_aside() {
        let dir = Folder::new("bad");
        std::fs::write(dir.0.join("icons.json"), "{oops").unwrap();
        assert_eq!(dir.open().state, State::default());
        assert!(dir.0.join("icons.json.bad").exists());
    }

    #[test]
    fn plasma_s_places_come_along_once() {
        let dir = Folder::new("plasma");
        let plasma = r#"
[Containments][2]
lastScreen=0
plugin=org.kde.panel

[Containments][1]
lastScreen=0
plugin=org.kde.plasma.folder

[Containments][1][General]
iconSize=2
sortMode=-1
lastResolution=1280x800
positions={"1280x800":["2","9","desktop:/my file.txt","1","3","desktop:/b.desktop","0","0"],"800x600":["1","4","desktop:/b.desktop","0","1"]}
"#;
        std::fs::write(dir.0.join("plasma"), plasma).unwrap();
        let mut icons = dir.open();
        assert_eq!(icons.state.options.icon_size, 48);
        assert_eq!(icons.layout(&names(&["my file.txt", "b.desktop"]), 12, 7), [(3, 1), (0, 0)]);
        // nothing there, or something else
        assert_eq!(from_plasma(""), State::default());
        assert_eq!(from_plasma("[Containments][1]\nlastScreen=0\nplugin=org.kde.plasma.folder\n[Containments][1][General]\npositions=oops").cells.len(), 0);
    }

    #[test]
    fn arrow_keys_go_to_the_closest_icon() {
        let cells = [(0, 0), (0, 1), (1, 0), (3, 1)];
        assert_eq!(next(&cells, 0, (0, 1)), 1);
        assert_eq!(next(&cells, 0, (1, 0)), 2);
        assert_eq!(next(&cells, 1, (1, 0)), 3);
        assert_eq!(next(&cells, 0, (-1, 0)), 0);
        assert_eq!(next(&cells, 99, (1, 0)), 0);
        assert_eq!(next(&[], 0, (1, 0)), 0);
    }
}
