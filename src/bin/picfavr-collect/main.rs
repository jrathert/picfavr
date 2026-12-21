//! PicFavr Collect: compare saved ratings and copy selected originals.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod aggregation;
mod copying;
mod results;

/// Start the organizer's resizable results table without opening a rating session.
fn main() -> std::process::ExitCode {
    let viewport = eframe::egui::ViewportBuilder::default()
        .with_inner_size([1000.0, 700.0])
        .with_min_inner_size([760.0, 360.0]);
    picfavr::startup::run("PicFavr Collect", viewport, results::Results::new)
}
