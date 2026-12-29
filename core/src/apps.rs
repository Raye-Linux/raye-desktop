//! Desktop entries in XDG precedence order. Only metadata is parsed here.
//! GIO launches the original file, including field codes and desktop actions.
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, Serialize)]
pub struct DesktopEntry {
    pub id: String,
    pub name: String,
    pub exec: String,
    pub icon: String,
    pub startup_wm_class: String,
    pub no_display: bool,
    pub hidden: bool,
    pub terminal: bool,
    pub categories: Vec<String>,
}

#[derive(Default)]
pub struct AppIndex {
    entries: HashMap<String, DesktopEntry>,
    aliases: HashMap<String, String>,
    paths: HashMap<String, PathBuf>,
}

fn key(name: &str) -> String {
    name.strip_suffix(".desktop").unwrap_or(name).to_lowercase()
}

impl AppIndex {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, entry: DesktopEntry) {
        if entry.hidden {
            return;
        }
        let id = key(&entry.id);
        if self.entries.contains_key(&id) {
            return;
        }
        if !entry.no_display {
            let alias = if entry.startup_wm_class.is_empty() {
                id.rsplit('.').next().unwrap_or_default().to_owned()
            } else {
                entry.startup_wm_class.to_lowercase()
            };
            self.aliases.entry(alias).or_insert_with(|| id.clone());
        }
        self.entries.insert(id, entry);
    }

    pub fn find_by_app_id(&self, name: &str) -> Option<&DesktopEntry> {
        let id = key(name);
        self.entries
            .get(&id)
            .or_else(|| self.entries.get(self.aliases.get(&id)?))
    }

    pub fn by_id(&self, name: &str) -> Option<&DesktopEntry> {
        self.entries.get(&key(name))
    }
    pub fn path(&self, id: &str) -> Option<&PathBuf> {
        self.paths.get(&key(id))
    }

    pub fn search(&self, query: &str) -> Vec<&DesktopEntry> {
        let query = query.to_lowercase();
        self.entries
            .values()
            .filter(|e| {
                !e.no_display
                    && (e.name.to_lowercase().contains(&query) || key(&e.id).contains(&query))
            })
            .collect()
    }

    pub fn scan(roots: &[PathBuf], locales: &[String]) -> Self {
        let mut index = Self::new();
        let mut seen = HashSet::new();
        for root in roots {
            let mut files = Vec::new();
            collect(root, &mut files);
            files.sort();
            for path in files {
                let Ok(relative) = path.strip_prefix(root) else {
                    continue;
                };
                let Some(name) = relative.to_str() else {
                    continue;
                };
                let id = name.replace('/', "-");
                let Ok(content) = std::fs::read_to_string(&path) else {
                    continue;
                };
                // A user Hidden=true file also masks the system copy.
                if !seen.insert(key(&id)) {
                    continue;
                }
                if let Some(entry) = parse(&id, &content, locales) {
                    if !entry.hidden {
                        index.paths.insert(key(&id), path);
                        index.insert(entry);
                    }
                }
            }
        }
        index
    }
}

fn collect(dir: &Path, files: &mut Vec<PathBuf>) {
    let Ok(children) = std::fs::read_dir(dir) else {
        return;
    };
    for child in children.flatten() {
        let Ok(kind) = child.file_type() else {
            continue;
        };
        let path = child.path();
        if kind.is_dir() {
            collect(&path, files);
        } else if path.extension().is_some_and(|ext| ext == "desktop") && path.is_file() {
            files.push(path);
        }
    }
}

pub fn parse_desktop_entry(id: &str, content: &str) -> Option<DesktopEntry> {
    parse(id, content, &[])
}

fn parse(id: &str, content: &str, locales: &[String]) -> Option<DesktopEntry> {
    let mut entry = DesktopEntry {
        id: id.into(),
        ..Default::default()
    };
    let mut section = false;
    let mut application = false;
    let mut best = usize::MAX;
    for line in content.lines().map(str::trim) {
        if line.starts_with('[') {
            section = line == "[Desktop Entry]";
            continue;
        }
        if !section {
            continue;
        }
        let Some((name, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match name.trim() {
            "Name" if best == usize::MAX => entry.name = value.into(),
            k if k.starts_with("Name[") && k.ends_with(']') => {
                if let Some(i) = locales.iter().position(|l| l == &k[5..k.len() - 1]) {
                    if i < best {
                        best = i;
                        entry.name = value.into();
                    }
                }
            }
            "Type" => application = value == "Application",
            "Exec" => {
                entry.exec = value
                    .split_whitespace()
                    .filter(|v| !matches!(*v, "%u" | "%U" | "%f" | "%F" | "%i" | "%c" | "%k"))
                    .collect::<Vec<_>>()
                    .join(" ")
            }
            "Icon" => entry.icon = value.into(),
            "StartupWMClass" => entry.startup_wm_class = value.into(),
            "NoDisplay" => entry.no_display = value == "true",
            "Hidden" => entry.hidden = value == "true",
            "Terminal" => entry.terminal = value == "true",
            "Categories" => {
                entry.categories = value
                    .split(';')
                    .filter(|c| !c.is_empty())
                    .map(String::from)
                    .collect()
            }
            _ => {}
        }
    }
    application.then_some(entry)
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parsing_valid() {
        let content = "[Desktop Entry]\nType=Application\nName=TestApp\nExec=testapp %u\nIcon=test_icon\nStartupWMClass=TestAppClass\nCategories=Utility;";
        let entry = parse_desktop_entry("testapp", content).unwrap();
        assert_eq!(entry.name, "TestApp");
        assert_eq!(entry.exec, "testapp");
        assert_eq!(entry.categories, ["Utility"]);
    }

    #[test]
    fn test_parsing_skips_action() {
        let content = "[Desktop Entry]\nType=Application\nName=App\n[Desktop Actionrun]\nName=Run\nExec=runcmd\n";
        let entry = parse_desktop_entry("app", content).unwrap();
        assert_eq!(entry.name, "App");
        assert!(entry.exec.is_empty());
    }

    #[test]
    fn test_parsing_no_display() {
        let content = "[Desktop Entry]\nType=Application\nNoDisplay=true\n";
        let entry = parse_desktop_entry("app", content).unwrap();
        assert!(entry.no_display);
    }

    #[test]
    fn test_lookup_by_wm_class() {
        let mut index = AppIndex::new();
        let entry = DesktopEntry {
            id: "app1".into(),
            name: "App1".into(),
            exec: "app1".into(),
            icon: "".into(),
            startup_wm_class: "App1Class".into(),
            no_display: false,
            hidden: false,
            terminal: false,
            categories: vec![],
        };
        index.insert(entry);
        assert!(index.find_by_app_id("app1class").is_some());
    }

    #[test]
    fn test_search_filters() {
        let mut index = AppIndex::new();
        index.insert(DesktopEntry {
            id: "a".into(),
            name: "Visible".into(),
            exec: "".into(),
            icon: "".into(),
            startup_wm_class: "".into(),
            no_display: false,
            hidden: false,
            terminal: false,
            categories: vec![],
        });
        index.insert(DesktopEntry {
            id: "b".into(),
            name: "Hidden".into(),
            exec: "".into(),
            icon: "".into(),
            startup_wm_class: "".into(),
            no_display: true,
            hidden: false,
            terminal: false,
            categories: vec![],
        });
        let results = index.search("");
        assert_eq!(results.len(), 1);
    }

    #[test]
    fn xdg_precedence_localisation_and_nested_entries() {
        use std::fs;
        let root = std::env::temp_dir().join(format!("raye-app-test-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let user = root.join("user");
        let system = root.join("system");
        fs::create_dir(&user).unwrap();
        fs::create_dir_all(system.join("vendor")).unwrap();
        let app = "[Desktop Entry]\nType=Application\nName=Chat\nName[fr]=Discussion\nIcon=chat\n";
        fs::write(system.join("vendor/org.Chat.desktop"), app).unwrap();
        fs::write(system.join("masked.desktop"), app).unwrap();
        fs::write(user.join("masked.desktop"), "[Desktop Entry]\nHidden=true").unwrap();
        let index = AppIndex::scan(&[user, system], &["fr".into()]);
        assert_eq!(index.find_by_app_id("chat").unwrap().name, "Discussion");
        assert_eq!(index.by_id("vendor-org.chat.desktop").unwrap().icon, "chat");
        assert!(index.by_id("masked").is_none());
        fs::remove_dir_all(root).unwrap();
    }
}
