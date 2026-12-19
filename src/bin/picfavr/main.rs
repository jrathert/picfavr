//! PicFavr: full-screen photo review and per-person ratings.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod viewer;

/// Start the full-screen rating application with an optional photo directory.
fn main() -> eframe::Result {
    let folder = match picfavr::folder_argument(std::env::args_os().skip(1)) {
        Ok(folder) => folder,
        Err(message) => {
            rfd::MessageDialog::new()
                .set_title("PicFavr")
                .set_description(message)
                .show();
            return Ok(());
        }
    };
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1000.0, 700.0])
            .with_fullscreen(true),
        ..Default::default()
    };
    eframe::run_native(
        "PicFavr",
        options,
        Box::new(move |cc| Ok(Box::new(viewer::Viewer::new(cc.egui_ctx.clone(), folder)))),
    )
}
