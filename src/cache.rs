//! Shared, disposable date index. See `docs/metadata-cache.md` for the file format.
use crate::{
    metadata::{self, Photo, Source},
    photos,
};
use chrono::{DateTime, Local, NaiveDateTime, Timelike, Utc};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, io, path::Path};

const FILE: &str = ".filecache.json";

/// Cache file header distinguishes this index from reviewer documents.
#[derive(Serialize, Deserialize)]
struct Cache {
    format: String,
    version: u8,
    photos: BTreeMap<String, Entry>,
}

/// Keep full precision for change detection, even though the UI shows seconds.
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
struct Entry {
    taken_at: NaiveDateTime,
    source: Source,
    modified: DateTime<Utc>,
    size: u64,
}

/// Publish a complete document in one rename. A failed write leaves the old index intact.
fn save(folder: &Path, cache: &Cache) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let mut temp = tempfile::NamedTempFile::new_in(folder)?;
    serde_json::to_writer_pretty(&mut temp, cache)?;
    temp.as_file().sync_all()?;
    temp.persist(folder.join(FILE))?;
    Ok(())
}

/// List photos oldest first. Stable sorting keeps the filename order for ties.
pub fn scan(folder: &Path) -> io::Result<Vec<Photo>> {
    scan_with(folder, metadata::capture)
}

/// Inject the reader so tests can count actual metadata reads on repeat visits.
fn scan_with(
    folder: &Path,
    mut read: impl FnMut(&Path) -> io::Result<Option<(NaiveDateTime, Source)>>,
) -> io::Result<Vec<Photo>> {
    let paths = photos::scan(folder)?;
    let directory = folder.join(crate::DIRECTORY);
    let old = fs::read(directory.join(FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Cache>(&bytes).ok())
        .filter(|c| c.format == "PicFavrCache" && c.version == 1);
    let mut cache = Cache {
        format: "PicFavrCache".into(),
        version: 1,
        photos: BTreeMap::new(),
    };
    let mut files = Vec::with_capacity(paths.len());
    for path in paths {
        let name = path.file_name().and_then(|s| s.to_str());
        let stamp = path
            .metadata()
            .ok()
            .and_then(|m| Some((DateTime::<Utc>::from(m.modified().ok()?), m.len())));
        let hit = name
            .and_then(|n| old.as_ref()?.photos.get(n))
            .filter(|e| Some((e.modified, e.size)) == stamp);
        let taken_at = if let (Some(name), Some(entry)) = (name, hit) {
            cache.photos.insert(name.into(), *entry);
            Some(entry.taken_at)
        } else {
            let result = read(&path);
            let date = result.as_ref().ok().copied().flatten().or_else(|| {
                let local = stamp?.0.with_timezone(&Local).naive_local();
                Some((local.with_nanosecond(0)?, Source::FileModified))
            });
            if result.is_ok()
                && let (Some(name), Some((modified, size)), Some((taken_at, source))) =
                    (name, stamp, date)
            {
                cache.photos.insert(
                    name.into(),
                    Entry {
                        taken_at,
                        source,
                        modified,
                        size,
                    },
                );
            }
            date.map(|d| d.0)
        };
        files.push(Photo { path, taken_at });
    }
    if old.as_ref().map(|c| &c.photos) != Some(&cache.photos)
        && (old.is_some() || !files.is_empty())
    {
        // A read-only folder is still useful for browsing or collecting.
        let _ = save(&directory, &cache);
    }
    files.sort_by_key(|p| (p.taken_at.is_none(), p.taken_at));
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, UNIX_EPOCH};

    /// Check both invalidation keys independently, including cached fallback dates.
    #[test]
    fn reuse_invalidate_prune_and_rebuild() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let index = root.join("picfavr/.filecache.json");
        let a = root.join("a.png");
        let b = root.join("b.jpg");
        let reads = || {
            let mut paths = Vec::new();
            scan_with(root, |path| {
                paths.push(path.to_owned());
                Ok(None)
            })
            .unwrap();
            paths
        };
        let stamp = UNIX_EPOCH + Duration::from_secs(1000000000);
        fs::File::create(&a).unwrap().set_modified(stamp).unwrap();
        assert_eq!(reads(), std::slice::from_ref(&a));
        fs::File::options()
            .write(true)
            .open(&index)
            .unwrap()
            .set_modified(stamp)
            .unwrap();
        assert!(reads().is_empty());
        assert_eq!(index.metadata().unwrap().modified().unwrap(), stamp);
        let file = fs::File::options().write(true).open(&a).unwrap();
        file.set_len(10).unwrap();
        file.set_modified(stamp).unwrap();
        drop(file);
        assert_eq!(reads(), std::slice::from_ref(&a));
        fs::File::options()
            .write(true)
            .open(&a)
            .unwrap()
            .set_modified(stamp + Duration::from_secs(60))
            .unwrap();
        assert_eq!(reads(), std::slice::from_ref(&a));
        fs::write(&b, []).unwrap();
        assert_eq!(reads(), std::slice::from_ref(&b));
        fs::remove_file(a).unwrap();
        assert!(reads().is_empty());
        assert!(!fs::read_to_string(&index).unwrap().contains("a.png"));
        fs::write(index, "{").unwrap();
        assert_eq!(reads(), [b]);
        assert!(reads().is_empty());
    }

    /// Transient read failures must not persist a fallback; cache writes are optional.
    #[test]
    fn unavailable_cache_or_photo() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::write(root.join("a.png"), []).unwrap();
        let photos = scan_with(root, |_| Err(io::ErrorKind::PermissionDenied.into())).unwrap();
        assert!(photos[0].taken_at.is_some());
        let index = root.join("picfavr/.filecache.json");
        fs::remove_file(&index).unwrap();
        fs::create_dir(&index).unwrap();
        let date = "2024-01-02T03:04:05".parse().unwrap();
        let photos = scan_with(root, |_| Ok(Some((date, Source::ExifOriginal)))).unwrap();
        assert_eq!(photos[0].taken_at, Some(date));
    }
}
