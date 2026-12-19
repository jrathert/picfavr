//! PicFavr Collect: compare saved ratings and copy selected originals.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod aggregation;
mod copying;
mod results;

/// Start the organizer's resizable results table without opening a rating session.
fn main() -> eframe::Result {
    let folder = match picfavr::folder_argument(std::env::args_os().skip(1)) {
        Ok(folder) => folder,
        Err(message) => {
            rfd::MessageDialog::new()
                .set_title("PicFavr Collect")
                .set_description(message)
                .show();
            return Ok(());
        }
    };
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1000.0, 700.0])
            .with_min_inner_size([760.0, 360.0]),
        ..Default::default()
    };
    eframe::run_native(
        "PicFavr Collect",
        options,
        Box::new(move |cc| Ok(Box::new(results::Results::new(cc.egui_ctx.clone(), folder)))),
    )
}
