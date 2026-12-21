# PicFavr source file guide

See [Architecture](architecture.md) for how data flows between modules and
[Rust project layout](rust-layout.md) for how Cargo builds them.

## Shared library

| Source file | Responsibility |
| --- | --- |
| [`src/lib.rs`](../src/lib.rs) | Exposes shared modules, parses the folder argument and runs folder scans on a worker. |
| [`src/startup.rs`](../src/startup.rs) | Configures the graphics backend, launches either native window and displays errors returned at startup. |
| [`src/cache.rs`](../src/cache.rs) | Validates cached dates, supplies filesystem fallbacks and sorts photos chronologically. |
| [`src/metadata.rs`](../src/metadata.rs) | Defines `Photo` and reads EXIF capture and digitization times. |
| [`src/language.rs`](../src/language.rs) | Selects the system language and contains all English and German labels, messages and number formatting. |
| [`src/photos.rs`](../src/photos.rs) | Scans a directory, decodes JPEG, PNG and HEIC/HEIF, handles orientation and resizing, and runs the background image loader. |
| [`src/ratings.rs`](../src/ratings.rs) | Defines the JSON format, validates files, maps keys to stars, manages a reviewer's edits and save deadlines, and exposes `read_scores` to Collect. |

## PicFavr — reviewer

Files in `src/bin/picfavr/`:

| Source file | Responsibility |
| --- | --- |
| [`main.rs`](../src/bin/picfavr/main.rs) | Sets the initial window size and starts the reviewer through the shared launcher. |
| [`viewer.rs`](../src/bin/picfavr/viewer.rs) | Handles the reviewer dialog, navigation, rating keys, temporary rotation, star drawing, progress, save requests and error recovery. |

## PicFavr Collect — organizer

Files in `src/bin/picfavr-collect/`:

| Source file | Responsibility |
| --- | --- |
| [`main.rs`](../src/bin/picfavr-collect/main.rs) | Starts the resizable results window and passes the optional folder to `Results`. |
| [`results.rs`](../src/bin/picfavr-collect/results.rs) | Draws the table and hover previews, handles input, asks for a destination and overwrite confirmation, and displays copy progress and errors. |
| [`aggregation.rs`](../src/bin/picfavr-collect/aggregation.rs) | Combines saved stars by filename, computes averages, sorts rows and tracks individual and range selections. |
| [`copying.rs`](../src/bin/picfavr-collect/copying.rs) | Checks destinations, identifies conflicts, copies original bytes through temporary files and reports each outcome. |

For example, to change the order of tied photos, start in `Summary::sort` in
`aggregation.rs`. To change how an average looks on screen, start in
`Results::table` in `results.rs`.
