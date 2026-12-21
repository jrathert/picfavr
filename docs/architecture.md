# PicFavr architecture

PicFavr and PicFavr Collect share a Rust library and exchange data through
[reviewer JSON files](saving-strategy.md). They run independently. See the
[source file guide](source-files.md) for module responsibilities and
[Rust project layout](rust-layout.md) for how Cargo connects the programs.

## Design decisions

- **Two executables, one library.** Reviewers can use PicFavr alone. Shared
  code keeps photo order, rating interpretation and translations consistent.
  All application text lives in [`language.rs`](../src/language.rs).
- **Local files.** One JSON document per reviewer lets people work
  independently without a server. A name selects a file; anyone with write
  access can edit it. Preferences travel with the review. There is no
  device-wide settings file.
- **One score scale.** Convert keys to stars at input. Collect can compare
  scores directly regardless of each person's keyboard convention.
- **Preserve originals.** Rotation affects the view only. Collect copies
  original bytes, including any embedded metadata such as GPS coordinates.
- **Separate ratings from derived data.** Leading dots reserve internal
  filenames. The date cache can be rebuilt from photos; ratings cannot.
  The Cargo package version and the two JSON schema versions are independent.

## Window startup

Both entry points call [`startup::run`](../src/startup.rs). On Windows,
the default `wgpu` instance enables only Direct3D 12. Restricting discovery
before adapter selection avoids probing Vulkan drivers that can crash during
initialization. An explicit `WGPU_BACKEND` overrides this choice. Linux and
macOS use the framework defaults.

Startup errors returned by `eframe` appear in a native dialog, independent
of the graphics renderer. See [Windows startup checks](development.md#windows-startup-checks)
for diagnostics. Without a folder argument, both programs open an empty
window and wait for **Open folder…** or `Ctrl+O`.

## UI and background work

`eframe` calls each application's `ui` method to draw a frame. In this
**immediate-mode UI**, the method describes the controls each frame while
`Viewer` or `Results` retains the selection and other state between frames.
`Loading<T>` runs a folder scan in a worker while the status bar shows
**Loading files…**. The UI checks for completion every 50 ms. Both programs
use [`cache::scan`](metadata-cache.md) to obtain the same chronological list.
Collect also reads ratings on that worker. Image decoding and photo copying
use separate workers. The viewer opens and saves reviewer files on the UI thread.

## Language selection

Both programs use [`language::current`](../src/language.rs). A `LazyLock`
reads the preferred system locale once and shares the result across threads.
The primary language tag `de` selects German, including `de-DE`, `de-AT`
and `de-CH`. All other or unavailable locales select English.

To review translations, edit the English and German pairs in `labels!` and
the formatting methods below them. `Language::decimal` formats averages
for display only. Sorting, filenames, keyboard shortcuts and JSON stay the
same in both languages. Native controls follow the OS; technical details
from system or decoder errors may use another language.

## From an arrow key to a photo

1. `Viewer::navigate` calls `advance` to choose the next index, wrapping at
   either end. `Viewer::load` sends a `Request` to `photos::loader`.
2. Each request has its own reply channel. `Display::Loading` holds the
   receiver. Moving on drops that receiver, so a late reply cannot replace
   the current photo. The worker skips intermediate queued requests.
3. `photos::preview` decodes the image, respects orientation and limits its
   dimensions. The worker sends pixels or an error and requests a repaint.
4. `Viewer::receive` checks for the reply without waiting. The UI displays
   a spinner, a message or the loaded texture. Resizing reuses the texture.

`Display::Photo` stores the texture and a clockwise quarter-turn count.
`R` adds one turn and `Shift+R` subtracts one, wrapping every four turns.
`fitted_rect` swaps the width and height for scaling on odd turns. `egui`
rotates the texture around its center. Loading a new photo creates a fresh
display with zero manual turns, preserving the decoder's orientation.

## From a rating key to disk

`Review::open` validates the reviewer's file. When a photo is visible,
`Viewer::navigate` uses `InputMode::stars` to [convert the key](rating-vs-ranking.md).
`Review::rate` updates a `BTreeMap` keyed by filename. Zero removes the entry.

`Review::deadline` uses `Instant`, Rust's monotonic clock. The UI requests a
repaint at the deadline, so autosave works even when the user stops typing.
`Viewer::flush` calls `Review::save`. A failed save keeps edits in memory and
lets the UI block a folder change or cancel a close request.

## From saved ratings to a collection

1. `Summary::load` indexes current photos and reads JSON files in `picfavr/`,
   skipping names beginning with a dot. Each valid file counts as one reviewer.
   **Ratings warnings…** lists invalid reviewer files and read errors.
2. Each row accumulates a sum and count. `Row::average` returns `None` for
   zero ratings. Sorting uses the unrounded average; the table shows two decimals.
   Equal averages favor more votes, then earlier dates, then filename.
3. `TableBuilder` draws visible rows. Hovering over a filename requests a
   preview after a short delay. `Thumbnails` caches up to 24 results in memory,
   fits images within 400 × 300 points and clears the cache on folder changes.
4. Each row keeps its selection and a stable ID from the directory scan.
   Shift-click finds the last clicked ID in the current order and applies
   that row's state across the inclusive range.
5. `Batch::plan` rejects the source directory and identifies conflicts.
   After any required confirmation, a worker stages each copy in the target
   directory and commits it separately. Unapproved conflicts are skipped.
   The UI reports progress and failures and blocks closing during the batch.
