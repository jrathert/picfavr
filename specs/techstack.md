# PicFavr tech stack

| Area | Technology and purpose |
| --- | --- |
| Language and build | Rust 2024 edition, Rust 1.95 or newer. One Cargo package builds a shared library and two executables. |
| Desktop UI | `eframe` hosts the windows, `egui` draws controls, `wgpu` renders them (Direct3D 12 by default on Windows) and `rfd` provides native dialogs. |
| Localization | `sys-locale` supplies the preferred system locale. Both programs compile the [English and German translations](../src/language.rs) into their executables. |
| Results table | `egui_extras::TableBuilder` provides fixed headers and scrollable rows. |
| Photos | `image` decodes JPEG and PNG. `zune-heic` includes an HEVC decoder for HEIC/HEIF still images. |
| Dates | `kamadak-exif` reads camera timestamps. `chrono` parses, validates and formats dates. |
| Background work | Rust worker threads handle folder scans, image decoding and photo copying. |
| Storage | `serde` and `serde_json` handle reviewer files and the [date cache](../docs/metadata-cache.md). `tempfile` stages both kinds of JSON and photo copies in the destination directory. |

See [Cargo.toml](../Cargo.toml) for dependencies and [Rust project layout](../docs/rust-layout.md)
for build commands.

## HEVC licensing

`zune-heic` offers MIT, Apache-2.0 or Zlib source licensing. Review its
[HEVC patent notice](https://docs.rs/zune-heic/latest/zune_heic/#patents)
before distributing builds.
