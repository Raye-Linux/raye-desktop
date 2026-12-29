//! What was copied: the history Win+V shows, its settings and its file.
//! Only texts are kept in it, as Raye is set up.

use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

/// A longer text can be pasted, but does not go into the history.
const LONGEST: usize = 1024 * 1024;

/// The user's choices, in the file Raye Settings writes (klipperrc).
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub max: usize,
    /// keep the history for the next sign-in
    pub keep: bool,
    /// bring back what was copied when the app it came from closes
    pub hold: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { max: 20, keep: true, hold: true }
    }
}

impl Settings {
    /// `texts`: the system's file first, the user's last.
    pub fn read(texts: &[String]) -> Settings {
        let mut out = Settings::default();
        for text in texts {
            let mut general = false;
            for line in text.lines().map(str::trim) {
                if line.starts_with('[') {
                    general = line == "[General]";
                    continue;
                }
                let Some((key, value)) = line.split_once('=').filter(|_| general) else { continue };
                let on = matches!(value.trim(), "true" | "1" | "on" | "yes");
                // "[$i]" and the like: flags of the key, not its name
                match key.split('[').next().unwrap_or_default().trim() {
                    "MaxClipItems" => out.max = value.trim().parse().unwrap_or(out.max).clamp(1, 2048),
                    "KeepClipboardContents" => out.keep = on,
                    "NoEmptyClipboard" => out.hold = on,
                    _ => {}
                }
            }
        }
        out
    }
}

pub struct Clips {
    file: PathBuf,
    settings: Settings,
    /// newest first
    texts: Vec<String>,
}

impl Clips {
    pub fn open(file: &Path, settings: Settings) -> Clips {
        let texts = match std::fs::read_to_string(file) {
            Ok(text) if settings.keep => serde_json::from_str(&text).unwrap_or_else(|e| {
                eprintln!("raye-desktop: the clipboard history cannot be read, it starts afresh: {e}");
                Vec::new()
            }),
            _ => Vec::new(),
        };
        let mut clips = Clips { file: file.into(), settings: Settings::default(), texts };
        clips.set(settings);
        clips
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// True when the list became shorter.
    pub fn set(&mut self, settings: Settings) -> bool {
        self.settings = settings;
        let before = self.texts.len();
        self.texts.truncate(self.settings.max);
        self.save();
        self.texts.len() != before
    }

    pub fn texts(&self) -> &[String] {
        &self.texts
    }

    /// Copied: first in the list, once. False when the list stays as it is.
    pub fn add(&mut self, text: &str) -> bool {
        if text.trim().is_empty() || text.len() > LONGEST || self.texts.first().is_some_and(|t| t == text) {
            return false;
        }
        self.texts.retain(|t| t != text);
        self.texts.insert(0, text.into());
        self.texts.truncate(self.settings.max);
        self.save();
        true
    }

    pub fn clear(&mut self) {
        self.texts.clear();
        self.save();
    }

    /// For the user's eyes only, whole or not at all. Nothing on the disk
    /// when it is not to be kept.
    fn save(&self) {
        let write = || -> std::io::Result<()> {
            let new = self.file.with_extension("json.new");
            if !self.settings.keep || self.texts.is_empty() {
                // a write cut short may have left the second one
                for file in [&new, &self.file] {
                    match std::fs::remove_file(file) {
                        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
                        _ => {}
                    }
                }
                return Ok(());
            }
            if let Some(dir) = self.file.parent() {
                std::fs::create_dir_all(dir)?;
            }
            let _ = std::fs::remove_file(&new);
            let mut out = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&new)?;
            out.write_all(serde_json::to_string(&self.texts)?.as_bytes())?;
            std::fs::rename(&new, &self.file)
        };
        if let Err(e) = write() {
            eprintln!("raye-desktop: the clipboard history is not saved: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    struct Folder(PathBuf);
    impl Folder {
        fn new(name: &str) -> Folder {
            let dir = std::env::temp_dir().join(format!("raye-clips-{}-{name}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            Folder(dir)
        }
        fn open(&self, settings: Settings) -> Clips {
            Clips::open(&self.0.join("clipboard.json"), settings)
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn the_newest_comes_first_and_only_once() {
        let dir = Folder::new("order");
        let mut clips = dir.open(Settings { max: 3, ..Settings::default() });
        for text in ["a", "b", "c", "a", "d"] {
            assert!(clips.add(text));
        }
        assert_eq!(clips.texts(), ["d", "a", "c"]);
        assert!(!clips.add("d"));
        assert!(!clips.add(" \n"));
        assert!(!clips.add(&"x".repeat(LONGEST + 1)));
        assert_eq!(clips.texts(), ["d", "a", "c"]);
    }

    #[test]
    fn it_is_there_at_the_next_sign_in_for_the_user_only() {
        let dir = Folder::new("keep");
        dir.open(Settings::default()).add("é");
        assert_eq!(dir.open(Settings::default()).texts(), ["é"]);
        let file = dir.0.join("clipboard.json");
        assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
        // turned off: the file goes, and nothing new is written
        let mut clips = dir.open(Settings { keep: false, ..Settings::default() });
        assert!(clips.texts().is_empty() && !file.exists());
        clips.add("b");
        assert!(!file.exists());
    }

    #[test]
    fn cleared_or_damaged_it_starts_afresh() {
        let dir = Folder::new("clear");
        let mut clips = dir.open(Settings::default());
        clips.add("a");
        std::fs::write(dir.0.join("clipboard.json.new"), "[\"a").unwrap();
        clips.clear();
        assert_eq!(std::fs::read_dir(&dir.0).unwrap().count(), 0, "nothing is left on the disk");
        std::fs::write(dir.0.join("clipboard.json"), "[oops").unwrap();
        assert!(dir.open(Settings::default()).texts().is_empty());
    }

    #[test]
    fn the_settings_are_those_of_raye_settings() {
        assert_eq!(Settings::read(&[]), Settings::default());
        let system = "[General]\nMaxClipItems[$i]=25\nNoEmptyClipboard=false\n".to_owned();
        let user = "[Actions]\nMaxClipItems=3\n[General]\nMaxClipItems=1\nKeepClipboardContents=false\n".to_owned();
        assert_eq!(Settings::read(std::slice::from_ref(&system)), Settings { max: 25, keep: true, hold: false });
        assert_eq!(Settings::read(&[system, user]), Settings { max: 1, keep: false, hold: false });
        assert_eq!(Settings::read(&["[General]\nMaxClipItems=0".into()]).max, 1);
    }

    #[test]
    fn a_smaller_history_forgets_the_oldest() {
        let dir = Folder::new("smaller");
        let mut clips = dir.open(Settings::default());
        clips.add("a");
        clips.add("b");
        assert!(clips.set(Settings { max: 1, ..Settings::default() }));
        assert_eq!(clips.texts(), ["b"]);
    }
}
