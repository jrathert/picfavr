//! A read-only snapshot of the photos and all valid reviewer files.
use picfavr::{cache, language, ratings};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::{fs, io};

/// The sortable table columns.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Column {
    Filename,
    Date,
    Count,
    Sum,
    Average,
}

/// A photo and its saved vote totals. Selection follows the photo across sorts.
pub struct Row {
    pub path: PathBuf,
    pub taken_at: Option<chrono::NaiveDateTime>,
    pub count: u64,
    pub sum: u64,
    pub selected: bool,
    // The scan's chronological position doubles as a stable identity across sorts.
    id: usize,
}

impl Row {
    /// Delay rounding until display. No votes means no average.
    pub fn average(&self) -> Option<f64> {
        (self.count != 0).then(|| self.sum as f64 / self.count as f64)
    }
}

/// Results for one folder, including skipped-file warnings and the range anchor.
#[derive(Default)]
pub struct Summary {
    pub rows: Vec<Row>,
    pub reviewers: usize,
    pub warnings: Vec<String>,
    anchor: Option<usize>,
}

impl Summary {
    /// Index the current photos once, then add each saved vote by exact filename.
    pub fn load(folder: &Path) -> io::Result<Self> {
        let mut summary = Self::default();
        let mut index = HashMap::new();
        for (id, photo) in cache::scan(folder)?.into_iter().enumerate() {
            let path = photo.path;
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                index.insert(name.to_owned(), id);
            }
            summary.rows.push(Row {
                path,
                taken_at: photo.taken_at,
                id,
                count: 0,
                sum: 0,
                selected: false,
            });
        }
        match fs::read_dir(folder.join(picfavr::DIRECTORY)) {
            Ok(entries) => {
                for entry in entries {
                    let path = match entry {
                        Ok(entry) => entry.path(),
                        Err(e) => {
                            summary.warnings.push(e.to_string());
                            continue;
                        }
                    };
                    // A leading dot reserves the file for internal use, including the cache.
                    if path
                        .file_name()
                        .is_some_and(|n| n.to_string_lossy().starts_with('.'))
                        || !path
                            .extension()
                            .is_some_and(|s| s.eq_ignore_ascii_case("json"))
                        || path.is_dir()
                    {
                        continue;
                    }
                    match ratings::read_scores(&path) {
                        Ok(scores) => {
                            summary.reviewers += 1;
                            for (name, score) in scores {
                                if let Some(&id) = index.get(&name) {
                                    summary.rows[id].count += 1;
                                    summary.rows[id].sum += u64::from(score);
                                }
                            }
                        }
                        Err(e) => summary.warnings.push(format!("{}: {e}", path.display())),
                    }
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => summary.warnings.push(format!(
                "{}: {e}",
                language::current().ratings_folder_error()
            )),
        }
        summary.sort(Column::Average, false);
        Ok(summary)
    }

    /// Break equal averages by participation, then use chronological scan order.
    pub fn sort(&mut self, column: Column, ascending: bool) {
        self.rows.sort_by(|a, b| {
            let order = match column {
                Column::Filename => a
                    .path
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .to_lowercase()
                    .cmp(&b.path.file_name().unwrap().to_string_lossy().to_lowercase()),
                Column::Date => {
                    if a.taken_at.is_none() != b.taken_at.is_none() {
                        return a.taken_at.is_none().cmp(&b.taken_at.is_none());
                    }
                    a.taken_at.cmp(&b.taken_at)
                }
                Column::Count => a.count.cmp(&b.count),
                Column::Sum => a.sum.cmp(&b.sum),
                Column::Average => {
                    if (a.count == 0) != (b.count == 0) {
                        return (a.count == 0).cmp(&(b.count == 0));
                    }
                    a.average()
                        .unwrap_or_default()
                        .total_cmp(&b.average().unwrap_or_default())
                }
            };
            let order = if ascending { order } else { order.reverse() };
            order
                .then_with(|| {
                    if column == Column::Average {
                        b.count.cmp(&a.count)
                    } else {
                        std::cmp::Ordering::Equal
                    }
                })
                .then(a.id.cmp(&b.id))
        });
    }

    /// Shift extends the last click's checked or unchecked state in display order.
    pub fn toggle(&mut self, index: usize, shift: bool) {
        if shift && let Some(start) = self.rows.iter().position(|row| Some(row.id) == self.anchor) {
            let checked = self.rows[start].selected;
            for row in &mut self.rows[start.min(index)..=start.max(index)] {
                row.selected = checked;
            }
        } else {
            self.rows[index].selected ^= true;
        }
        self.anchor = Some(self.rows[index].id);
    }

    /// A bulk change clears the old range anchor.
    pub fn select_all(&mut self, selected: bool) {
        for row in &mut self.rows {
            row.selected = selected;
        }
        self.anchor = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Equal votes follow camera order, while clicking Filename sorts independently.
    #[test]
    fn chronological_ties_and_date_column() {
        let dir = tempfile::tempdir().unwrap();
        for (name, seconds) in [("a.jpg", 200), ("z.jpg", 100), ("b.jpg", 200)] {
            let file = fs::File::create(dir.path().join(name)).unwrap();
            file.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(seconds))
                .unwrap();
        }
        let mut s = Summary::load(dir.path()).unwrap();
        let names = |s: &Summary| {
            s.rows
                .iter()
                .map(|r| r.path.file_name().unwrap().to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(names(&s), ["z.jpg", "a.jpg", "b.jpg"]);
        s.sort(Column::Filename, true);
        assert_eq!(names(&s), ["a.jpg", "b.jpg", "z.jpg"]);
        s.sort(Column::Date, false);
        assert_eq!(names(&s), ["a.jpg", "b.jpg", "z.jpg"]);
        s.sort(Column::Date, true);
        assert_eq!(names(&s), ["z.jpg", "a.jpg", "b.jpg"]);
    }

    /// Combine scores independently of keyboard preferences and ignore missing votes.
    #[test]
    fn saved_stars_only_and_stable_sorting() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for name in ["a.jpg", "b.jpg", "c.heic", "d.png", "e.jpg"] {
            fs::write(root.join(name), []).unwrap();
        }
        let empty = Summary::load(root).unwrap();
        assert_eq!(empty.rows.len(), 5);
        assert!(empty.warnings.is_empty());
        let votes = root.join("picfavr");
        assert!(votes.join(".filecache.json").is_file());
        assert_eq!(empty.reviewers, 0);
        fs::write(votes.join("alice.json"), r#"{"format":"PicFavr","version":1,"input_mode":"one_is_best","ratings":{"b.jpg":5,"a.jpg":5,"c.heic":4,"gone.png":2,"e.jpg":5}}"#).unwrap();
        fs::write(
            votes.join("bob.JSON"),
            r#"{"format":"PicFavr","version":1,"ratings":{"b.jpg":5,"c.heic":3}}"#,
        )
        .unwrap();
        fs::write(votes.join("bad.json"), "invalid").unwrap();
        fs::copy(votes.join("alice.json"), votes.join(".internal.JSON")).unwrap();
        let mut s = Summary::load(root).unwrap();
        assert_eq!(s.reviewers, 2);
        assert_eq!(s.warnings.len(), 1);
        assert!(s.warnings[0].contains("bad.json"));
        assert_eq!(
            s.rows.iter().map(|r| r.id).collect::<Vec<_>>(),
            [1, 0, 4, 2, 3]
        );
        assert_eq!(
            (s.rows[3].count, s.rows[3].sum, s.rows[3].average()),
            (2, 7, Some(3.5))
        );
        assert_eq!(s.rows[4].average(), None);
        s.sort(Column::Average, true);
        assert_eq!(s.rows[0].id, 2);
        assert_eq!(s.rows[4].average(), None);
        s.sort(Column::Sum, false);
        assert_eq!(s.rows[0].sum, 10);
        s.sort(Column::Count, true);
        assert_eq!(s.rows[0].count, 0);
    }

    /// After sorting, Shift uses the same anchor photo at its new position.
    #[test]
    fn select_and_clear_ranges_across_sorts() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["a.jpg", "b.jpg", "c.jpg", "d.jpg"] {
            fs::write(dir.path().join(name), []).unwrap();
        }
        let mut s = Summary::load(dir.path()).unwrap();
        s.toggle(0, false);
        s.sort(Column::Filename, false);
        s.toggle(1, true);
        assert_eq!(
            s.rows.iter().map(|r| r.selected).collect::<Vec<_>>(),
            [false, true, true, true]
        );
        s.toggle(3, false);
        s.toggle(1, true);
        assert!(s.rows.iter().all(|r| !r.selected));
        s.select_all(true);
        assert!(s.rows.iter().all(|r| r.selected));
    }
}
