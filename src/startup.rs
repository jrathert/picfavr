//! Native window creation and startup diagnostics shared by both executables.

use crate::{folder_argument, language::current};
use eframe::{NativeOptions, egui};
use std::{path::PathBuf, process::ExitCode};

/// Use a normal desktop window. The viewer can switch to full screen with F11.
fn window_options(viewport: egui::ViewportBuilder) -> NativeOptions {
    let options = NativeOptions {
        viewport,
        ..Default::default()
    };
    #[cfg(windows)]
    let options = windows_graphics(options, eframe::wgpu::Backends::from_env());
    options
}

/// Restrict backend discovery before wgpu probes drivers: even probing Vulkan
/// can crash some drivers. An explicit WGPU_BACKEND still takes precedence.
#[cfg(windows)]
fn windows_graphics(
    mut options: NativeOptions,
    requested: Option<eframe::wgpu::Backends>,
) -> NativeOptions {
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup {
        setup.instance_descriptor.backends = requested.unwrap_or(eframe::wgpu::Backends::DX12);
    }
    options
}

/// A native dialog works even when graphics initialization fails and the
/// Windows GUI executable has no console to display the returned error.
fn report_error(title: &str, message: &str) -> ExitCode {
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title(title)
        .set_description(message)
        .show();
    ExitCode::FAILURE
}

/// Parse the optional folder and construct the selected app once egui is ready.
pub fn run<A: eframe::App + 'static>(
    title: &'static str,
    viewport: egui::ViewportBuilder,
    create: fn(egui::Context, Option<PathBuf>) -> A,
) -> ExitCode {
    let folder = match folder_argument(std::env::args_os().skip(1)) {
        Ok(folder) => folder,
        Err(message) => return report_error(title, message),
    };
    let options = window_options(viewport);
    let result = eframe::run_native(
        title,
        options,
        Box::new(move |cc| Ok(Box::new(create(cc.egui_ctx.clone(), folder)))),
    );
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let message = format!("{}\n\n{error}", current().window_error());
            report_error(title, &message)
        }
    }
}

/// Check the actual instance descriptor without loading drivers or changing
/// the process environment while other tests are running.
#[cfg(windows)]
#[test]
fn windows_backend_default_and_override() {
    use eframe::wgpu::Backends;
    for (requested, expected) in [(None, Backends::DX12), (Some(Backends::GL), Backends::GL)] {
        let options = windows_graphics(NativeOptions::default(), requested);
        let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = options.wgpu_options.wgpu_setup else {
            panic!("Expected a new graphics instance");
        };
        assert_eq!(setup.instance_descriptor.backends, expected);
    }
}
