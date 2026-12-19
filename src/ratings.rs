//! The ratings file format and one reviewer's local save schedule.
//!
//! Convert keys with [`InputMode::stars`] before calling [`Review::rate`].
//! [`read_scores`] returns star counts directly. See `docs/saving-strategy.md`
//! for the JSON schema and recovery procedures.

use crate::language::current;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::DIRECTORY;

const IDLE: Duration = Duration::from_secs(5);
const MAX_WAIT: Duration = Duration::from_secs(60);

/// The keyboard convention belongs to a reviewer. Stored scores always count stars.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputMode {
    /// School grades: pressing 1 awards five stars.
    #[default]
    OneIsBest,
    /// Star counts: pressing 5 awards five stars.
    FiveIsBest,
}

impl InputMode {
    /// Reverse only the five rating keys. Zero always means "clear".
    pub fn stars(self, key: u8) -> u8 {
        match (self, key) {
            (Self::OneIsBest, 1..=5) => 6 - key,
            _ => key,
        }
    }
}

/// The on-disk schema. The sorted map gives repeatable filename order in JSON.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    format: String,
    version: u32,
    #[serde(default)]
    input_mode: InputMode,
    ratings: BTreeMap<String, u8>,
}

/// Validate the same format, schema version and score range for both programs.
fn parse(bytes: &[u8]) -> Result<Document, String> {
    let doc: Document = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    if doc.format != "PicFavr"
        || doc.version != 1
        || doc.ratings.values().any(|r| !(1..=5).contains(r))
    {
        return Err(current().invalid_document().into());
    }
    Ok(doc)
}

/// Read only the saved star counts. Never create a reviewer or apply a key mapping.
pub fn read_scores(path: &Path) -> Result<BTreeMap<String, u8>, String> {
    Ok(parse(&fs::read(path).map_err(|e| e.to_string())?)?.ratings)
}

/// Two timestamps allow an idle timeout with a fixed maximum wait.
struct Pending {
    first: Instant,
    latest: Instant,
}

/// A reviewer's active document, last saved bytes and pending autosave state.
/// Edits stay in memory until the caller invokes [`Review::save`].
pub struct Review {
    name: String,
    path: PathBuf,
    document: Document,
    original: Option<Vec<u8>>,
    pending: Option<Pending>,
}

/// Keep the reviewer name within one portable filename, including on Windows.
fn validate(name: &str) -> Result<(), String> {
    if name.starts_with('.') {
        return Err(current().reserved_prefix().into());
    }
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    let device = matches!(
        stem.as_str(),
        "CON" | "NUL" | "AUX" | "PRN" | "CONIN$" | "CONOUT$"
    ) || ["COM", "LPT"].iter().any(|prefix| {
        stem.strip_prefix(prefix)
            .is_some_and(|s| s.chars().count() == 1 && "0123456789¹²³".contains(s))
    });
    if name.is_empty()
        || name.len() > 100
        || name.ends_with('.')
        || device
        || name
            .chars()
            .any(|c| c.is_control() || r#"<>:"/\|?*"#.contains(c))
    {
        return Err(current().invalid_name().into());
    }
    Ok(())
}

/// Only a missing file means a new review. Other I/O errors must reach the user.
fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

impl Review {
    /// Validate the complete file before accepting edits. Keep the original bytes
    /// so a later save can detect changes made by another process or sync client.
    pub fn open(folder: &Path, name: &str) -> Result<Self, String> {
        let name = name.trim();
        validate(name)?;
        let path = folder.join(DIRECTORY).join(format!("{name}.json"));
        let original = read(&path).map_err(|e| current().read_error(&path, &e))?;
        let document = match &original {
            Some(bytes) => parse(bytes).map_err(|e| current().invalid_file(name, &e))?,
            None => Document {
                format: "PicFavr".into(),
                version: 1,
                input_mode: InputMode::default(),
                ratings: BTreeMap::new(),
            },
        };
        Ok(Self {
            name: name.into(),
            path,
            document,
            original,
            pending: None,
        })
    }

    /// Borrow the reviewer name for the status bar without copying it.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Return the convention to show in the dialog and status bar.
    pub fn input_mode(&self) -> InputMode {
        self.document.input_mode
    }

    /// Schedule a changed preference for saving even if no score changes.
    pub fn set_input_mode(&mut self, mode: InputMode, now: Instant) {
        if self.document.input_mode != mode {
            self.document.input_mode = mode;
            self.mark_changed(now);
        }
    }

    /// An absent filename represents an unrated photo.
    pub fn score(&self, file: &str) -> Option<u8> {
        self.document.ratings.get(file).copied()
    }

    /// Record a score or clear it with zero. Only actual changes reset the idle timer.
    pub fn rate(&mut self, file: &str, score: u8, now: Instant) {
        if score > 5 || self.score(file).unwrap_or(0) == score {
            return;
        }
        if score == 0 {
            self.document.ratings.remove(file);
        } else {
            self.document.ratings.insert(file.into(), score);
        }
        self.mark_changed(now);
    }

    /// Scores and preferences share one autosave deadline.
    fn mark_changed(&mut self, now: Instant) {
        self.pending
            .get_or_insert(Pending {
                first: now,
                latest: now,
            })
            .latest = now;
    }

    /// Later edits move the idle deadline, but the first edit caps the wait.
    pub fn deadline(&self) -> Option<Instant> {
        self.pending
            .as_ref()
            .map(|p| (p.latest + IDLE).min(p.first + MAX_WAIT))
    }

    /// Commit the whole document locally. On any failure `?` returns before
    /// clearing `pending`, leaving all scores available for a retry.
    pub fn save(&mut self) -> io::Result<()> {
        if self.pending.is_none() {
            return Ok(());
        }
        let folder = self.path.parent().unwrap();
        if !folder.exists() {
            fs::create_dir(folder)?;
        }
        let bytes = serde_json::to_vec_pretty(&self.document)?;
        let mut temp = tempfile::NamedTempFile::new_in(folder)?;
        temp.write_all(&bytes)?;
        temp.as_file().sync_all()?;
        if read(&self.path)? != self.original {
            return Err(io::Error::other(current().conflict()));
        }
        if self.original.is_some() {
            temp.persist(&self.path)?;
        } else {
            temp.persist_noclobber(&self.path)?;
        }
        self.original = Some(bytes);
        self.pending = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Both input conventions produce the same range of stars and preserve clear.
    #[test]
    fn keyboard_mapping() {
        let keys = [0, 1, 2, 3, 4, 5];
        assert_eq!(
            keys.map(|k| InputMode::default().stars(k)),
            [0, 5, 4, 3, 2, 1]
        );
        assert_eq!(keys.map(|k| InputMode::FiveIsBest.stars(k)), keys);
    }

    /// Opening a file without an explicit mode leaves it untouched. A preference-only edit uses
    /// normal autosave and keeps the original scores through both mode changes.
    #[test]
    fn legacy_review_and_mode_changes_preserve_stars() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join(DIRECTORY)).unwrap();
        let path = dir.path().join("picfavr/A.json");
        let old = r#"{"format":"PicFavr","version":1,"ratings":{"a.jpg":5}}"#;
        fs::write(&path, old).unwrap();
        let open = || Review::open(dir.path(), "A").unwrap();
        let mut r = open();
        let now = Instant::now();
        assert_eq!(r.input_mode(), InputMode::OneIsBest);
        r.set_input_mode(InputMode::OneIsBest, now);
        assert_eq!(r.deadline(), None);
        r.save().unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), old);
        for mode in [InputMode::FiveIsBest, InputMode::OneIsBest] {
            r.set_input_mode(mode, now);
            assert_eq!(r.deadline(), Some(now + IDLE));
            r.save().unwrap();
            r = open();
            assert_eq!(r.input_mode(), mode);
            assert_eq!(r.score("a.jpg"), Some(5));
            assert_eq!(
                Review::open(dir.path(), "B").unwrap().input_mode(),
                InputMode::OneIsBest
            );
        }
    }

    /// Simulate a continuous review without sleeping for a real minute.
    #[test]
    fn idle_deadline_moves_but_maximum_is_fixed() {
        let dir = tempfile::tempdir().unwrap();
        let mut r = Review::open(dir.path(), "Anne").unwrap();
        let at = Instant::now();
        r.rate("a", 0, at);
        r.save().unwrap();
        assert!(!dir.path().join(DIRECTORY).exists());
        r.rate("a", 1, at);
        r.rate("a", 1, at + Duration::from_secs(2));
        assert_eq!(r.deadline(), Some(at + Duration::from_secs(5)));
        for n in (4..60).step_by(4) {
            r.rate(&n.to_string(), 3, at + Duration::from_secs(n));
            assert_eq!(
                r.deadline(),
                Some(at + Duration::from_secs((n + 5).min(60)))
            );
        }
        r.save().unwrap();
        assert_eq!(r.deadline(), None);
        r.rate("a", 2, at + Duration::from_secs(61));
        assert_eq!(r.deadline(), Some(at + Duration::from_secs(66)));
    }

    /// Reopen real JSON files and verify replacement, clearing and reviewer isolation.
    #[test]
    fn round_trip_keeps_missing_photos() {
        let dir = tempfile::tempdir().unwrap();
        let open = |name| Review::open(dir.path(), name).unwrap();
        let mut r = open(" Zoë ");
        r.rate("absent.jpg", 4, Instant::now());
        r.rate("a.png", 1, Instant::now());
        r.save().unwrap();
        let mut r = open("Zoë");
        r.rate("a.png", 0, Instant::now());
        r.rate("b.heic", 5, Instant::now());
        r.save().unwrap();
        let json: serde_json::Value =
            serde_json::from_slice(&fs::read(dir.path().join("picfavr/Zoë.json")).unwrap())
                .unwrap();
        assert_eq!(
            json,
            serde_json::json!({"format":"PicFavr","version":1,"input_mode":"one_is_best","ratings":{"absent.jpg":4,"b.heic":5}})
        );
        assert_eq!(open("Bob").score("absent.jpg"), None);
    }

    /// Invalid names and incompatible documents must fail before editing begins.
    #[test]
    fn rejects_bad_names_and_documents() {
        let dir = tempfile::tempdir().unwrap();
        for name in [".filecache", " .FileCache ", ".settings"] {
            assert!(Review::open(dir.path(), name).is_err());
        }
        assert!(Review::open(dir.path(), "A.B").is_ok());
        for name in [" ", "../a", "a\\b", "C:x", "NUL", "con.txt", "a.", "lpt1"] {
            assert!(Review::open(dir.path(), name).is_err());
        }
        fs::create_dir(dir.path().join(DIRECTORY)).unwrap();
        let path = dir.path().join("picfavr/A.json");
        for data in [
            "{",
            "{}",
            r#"{"format":"PicFavr","version":2,"ratings":{}}"#,
            r#"{"format":"Other","version":1,"ratings":{}}"#,
            r#"{"format":"PicFavr","version":1,"input_mode":"unknown","ratings":{}}"#,
            r#"{"format":"PicFavr","version":1,"ratings":{"x":6}}"#,
        ] {
            fs::write(&path, data).unwrap();
            assert!(Review::open(dir.path(), "A").is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), data);
        }
    }

    /// Simulate a write conflict, then remove the obstruction and retry.
    #[test]
    fn failed_save_preserves_both_versions() {
        let dir = tempfile::tempdir().unwrap();
        let mut r = Review::open(dir.path(), "A").unwrap();
        r.rate("x", 4, Instant::now());
        r.save().unwrap();
        let old = fs::read(&r.path).unwrap();
        r.rate("x", 2, Instant::now());
        fs::write(&r.path, "external").unwrap();
        assert!(r.save().is_err());
        assert!(r.deadline().is_some());
        assert_eq!(fs::read_to_string(&r.path).unwrap(), "external");
        fs::write(&r.path, old).unwrap();
        r.save().unwrap();
        assert_eq!(Review::open(dir.path(), "A").unwrap().score("x"), Some(2));
    }
}
