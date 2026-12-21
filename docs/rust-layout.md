# How Cargo builds the two PicFavr programs

## Why two executables?

Reviewers need only `picfavr.exe`. The organizer uses `picfavr-collect.exe`
to compare ratings and copy favorites. The two programs share Rust code at
build time and communicate through saved JSON at run time.

## One package, three crates

A **package** is the project Cargo manages using a `Cargo.toml` manifest.
A **target** tells Cargo what to build. A **crate** is a unit of Rust code
compiled together, starting from a file called its *crate root*. PicFavr has
one package with a library target and two binary targets, each with its own
crate root.

```text
PicFavr/
├── Cargo.toml                package name, dependencies and default program
├── Cargo.lock                exact dependency versions chosen by Cargo
├── src/
│   ├── lib.rs                library crate root: picfavr
│   ├── cache.rs              shared photo date index
│   ├── language.rs           German and English interface text
│   ├── metadata.rs           EXIF extraction
│   ├── photos.rs
│   ├── ratings.rs
│   ├── startup.rs            native windows and graphics configuration
│   └── bin/
│       ├── picfavr/
│       │   ├── main.rs       binary crate root: picfavr
│       │   └── viewer.rs
│       └── picfavr-collect/
│           ├── main.rs       binary crate root: picfavr-collect
│           ├── results.rs
│           ├── aggregation.rs
│           └── copying.rs
├── docs/                     guides and design decisions
├── specs/                    mission, technology choices and roadmap
└── target/                   generated build output
```

Cargo automatically recognizes `src/lib.rs` and each `src/bin/<name>/main.rs`.
The directory name supplies the binary name. These conventions let us omit
explicit `[lib]` and `[[bin]]` sections in `Cargo.toml`. Each `main.rs` has
its own `fn main()`. The library has no entry point of its own.

## Reading the module paths

A **module** groups related items inside a crate. In Collect's `main.rs`,
`mod aggregation;` tells Rust to load the sibling file `aggregation.rs`.
Collect's `results.rs` imports items from both the binary and the library:

```rust
use crate::aggregation::{Column, Summary};
use picfavr::photos::{self, Preview, Request};
```

- `crate::` starts at the root of the crate being compiled. Here it means
  Collect's `main.rs`, so `Column` and `Summary` come from Collect.
- `picfavr::` refers to the package's library crate. Both binaries can use
  this path, even though the reviewer executable is also named `picfavr`.
- `self` inside the braces imports the `photos` module itself, allowing calls
  such as `photos::loader(ctx)` alongside the shorter type name `Request`.

`mod` declares a module. `use` brings an existing item into scope.

## Visibility: who can call what?

Rust items are private by default. A private helper such as `ratings::parse`
can be used within its module and descendants, including its nested tests.
`pub(crate)` makes an item available throughout its own crate. The two
executables are separate crates, so they cannot call a library function marked
`pub(crate)`, even though all three crates belong to one package.

For callers in another crate, the library exposes a public path. For example,
`pub mod ratings;` in `lib.rs` and `pub fn read_scores` in `ratings.rs` let
Collect call `picfavr::ratings::read_scores`. The JSON document type and the
parser can stay private. Changes to validation therefore apply to both tools.

## Build, run and test

Run these commands from the directory containing `Cargo.toml`:

```powershell
cargo build --release
cargo run --release --bin picfavr
cargo run --release --bin picfavr-collect -- "C:\Photos\Holiday"
```

`--bin` selects a binary target. The separate `--` ends Cargo's arguments;
everything after it goes to the program. With `default-run = "picfavr"` in
the manifest, `cargo run --release` starts the reviewer. This setting leaves
`cargo build --release` free to build both programs.

On Windows the executables are `target\release\picfavr.exe` and
`target\release\picfavr-collect.exe`. The linker includes the Rust library
code each program needs, so there is no separate PicFavr DLL to ship. The
trade-off is disk space: both files contain some of the same GUI and image
decoder code.

Tests live alongside the code they exercise. Run all standard tests or choose
one target:

```powershell
cargo test --release
cargo test --release --lib
cargo test --release --bin picfavr
cargo test --release --bin picfavr-collect
```

See the [developer guide](development.md) for the full verification routine
and optional local photo tests.

## Browse the code with Rustdoc

`cargo doc --lib --no-deps --open` opens the shared library's public API.
To explore implementation details, include private items. Generate the
library and binary docs separately because the library and reviewer both
use the crate name `picfavr` and would share an output path.

```powershell
cargo doc --locked --lib --no-deps --document-private-items --open
cargo doc --locked --bins --no-deps --document-private-items --open
```

In the development profile, `Cargo.toml` gives `zune-heic` optimization
level 2 to speed up decoding while keeping PicFavr easy to debug.

See the [source file guide](source-files.md) to locate a feature and
[Architecture](architecture.md) to trace a rating or copy operation.
