//! PicFavr: photo review and per-person ratings.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod viewer;

/// Start the reviewer in a resizable window with the standard title bar.
fn main() -> std::process::ExitCode {
    let viewport = eframe::egui::ViewportBuilder::default().with_inner_size([1000.0, 700.0]);
    picfavr::startup::run("PicFavr", viewport, viewer::Viewer::new)
}
