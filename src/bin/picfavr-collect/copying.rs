//! Plan a copy batch before asking for confirmation. Each destination is committed
//! only after its full contents have been written.
use picfavr::language::current;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// A source and whether its target existed when the batch was planned.
struct Job {
    source: PathBuf,
    replace: bool,
}

/// Planned copies for one destination. The caller must confirm any
/// [`Batch::conflicts`] before calling [`Batch::run`].
pub struct Batch {
    destination: PathBuf,
    jobs: Vec<Job>,
}

impl Batch {
    /// Resolve folder aliases and remember which names existed at confirmation.
    pub fn plan(folder: &Path, destination: &Path, sources: Vec<PathBuf>) -> io::Result<Self> {
        let destination = destination.canonicalize()?;
        if folder.canonicalize()? == destination {
            return Err(io::Error::other(current().same_folder()));
        }
        let jobs = sources
            .into_iter()
            .map(|source| {
                let target = destination.join(source.file_name().unwrap());
                let replace = fs::symlink_metadata(target).is_ok_and(|m| m.is_file());
                Job { source, replace }
            })
            .collect();
        Ok(Self { destination, jobs })
    }

    /// Count regular files that need explicit permission to replace.
    pub fn conflicts(&self) -> usize {
        self.jobs.iter().filter(|job| job.replace).count()
    }

    /// Report one outcome per file, continuing even if a source disappeared.
    pub fn run(self, mut report: impl FnMut(Result<(), String>)) {
        for job in self.jobs {
            let name = job.source.file_name().unwrap();
            let target = self.destination.join(name);
            report(copy_one(&job, &target).map_err(|e| format!("{}: {e}", name.to_string_lossy())));
        }
    }
}

/// Stage bytes beside the target so a failed copy cannot truncate an old photo.
/// A new file appearing after confirmation must never be silently overwritten.
fn copy_one(job: &Job, target: &Path) -> io::Result<()> {
    if !fs::symlink_metadata(&job.source)?.is_file() {
        return Err(io::Error::other(current().invalid_source()));
    }
    if let Ok(meta) = fs::symlink_metadata(target) {
        if !meta.is_file() || !job.replace {
            return Err(io::Error::other(current().unapproved()));
        }
        if job.source.canonicalize()? == target.canonicalize()? {
            return Err(io::Error::other(current().same_file()));
        }
    }
    let mut input = fs::File::open(&job.source)?;
    let mut temp = tempfile::NamedTempFile::new_in(target.parent().unwrap())?;
    io::copy(&mut input, &mut temp)?;
    temp.as_file().sync_all()?;
    if job.replace {
        temp.persist(target)?;
    } else {
        temp.persist_noclobber(target)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Exercise successful writes, a disappeared source and a late conflict in one batch.
    #[test]
    fn copying_protects_sources_and_unconfirmed_files() {
        let from = tempfile::tempdir().unwrap();
        let to = tempfile::tempdir().unwrap();
        let dest = to.path();
        let source = from.path();
        let files = ["a.jpg", "b.jpg", "c.jpg", "d.jpg"].map(|n| source.join(n));
        for file in &files {
            fs::write(file, b"photo").unwrap();
        }
        assert!(Batch::plan(source, source, files.to_vec()).is_err());
        fs::write(dest.join("a.jpg"), b"keep").unwrap();
        fs::write(dest.join("b.jpg"), b"replace").unwrap();
        let batch = Batch::plan(source, dest, files.to_vec()).unwrap();
        assert_eq!(batch.conflicts(), 2);
        fs::remove_file(&files[0]).unwrap();
        fs::write(dest.join("c.jpg"), b"late").unwrap();
        let mut outcomes = Vec::new();
        batch.run(|result| outcomes.push(result.is_ok()));
        assert_eq!(outcomes, [false, true, false, true]);
        assert_eq!(fs::read(dest.join("a.jpg")).unwrap(), b"keep");
        assert_eq!(fs::read(dest.join("b.jpg")).unwrap(), b"photo");
        assert_eq!(fs::read(dest.join("c.jpg")).unwrap(), b"late");
        assert_eq!(fs::read(dest.join("d.jpg")).unwrap(), b"photo");
        assert_eq!(fs::read(&files[1]).unwrap(), b"photo");
    }
}
