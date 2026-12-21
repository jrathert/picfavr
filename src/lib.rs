//! Shared photo handling, ratings and command-line conventions for PicFavr.
//!
//! Both programs use [`cache::scan`] and [`photos::loader`]. The reviewer
//! edits a [`ratings::Review`], while Collect reads saved stars with
//! [`ratings::read_scores`]. See `docs/architecture.md` for the data flow.

pub mod cache;
pub mod language;
pub mod metadata;
pub mod photos;
pub mod ratings;
pub mod startup;

use std::{ffi::OsString, path::PathBuf};

/// Subdirectory of the photo folder for reviewer files and the shared date cache.
pub const DIRECTORY: &str = "picfavr";

/// One background folder scan. Each program supplies its own result type.
pub struct Loading<T>(std::thread::JoinHandle<std::io::Result<T>>);

impl<T: Send + 'static> Loading<T> {
    /// Move the folder and scanner onto a worker, leaving the UI free to repaint.
    pub fn start(folder: PathBuf, scan: fn(&std::path::Path) -> std::io::Result<T>) -> Self {
        Self(std::thread::spawn(move || scan(&folder)))
    }

    /// Only join a finished worker. Take ownership once so we cannot join twice.
    pub fn poll(
        slot: &mut Option<Self>,
        ctx: &eframe::egui::Context,
    ) -> Option<std::io::Result<T>> {
        if !slot.as_ref()?.0.is_finished() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
            return None;
        }
        Some(
            slot.take()?
                .0
                .join()
                .unwrap_or_else(|_| Err(std::io::Error::other(language::current().scan_failed()))),
        )
    }
}

/// Parse arguments after the program name, keeping the native path intact.
/// `Ok(None)` lets either application start with an empty window.
pub fn folder_argument(
    mut args: impl Iterator<Item = OsString>,
) -> Result<Option<PathBuf>, &'static str> {
    let Some(folder) = args.next() else {
        return Ok(None);
    };
    if args.next().is_some() || folder.to_string_lossy().starts_with('-') {
        return Err(language::current().invalid_args());
    }
    Ok(Some(folder.into()))
}

/// Both applications accept zero or one folder, including paths with spaces.
#[test]
fn launch_arguments() {
    let parse = |args: &[&str]| folder_argument(args.iter().map(OsString::from));
    assert_eq!(parse(&[]), Ok(None));
    assert_eq!(parse(&["My photos"]), Ok(Some(PathBuf::from("My photos"))));
    assert!(parse(&["one", "two"]).is_err());
    assert!(parse(&["-x"]).is_err());
}
