# Developing PicFavr

The [reviewer and organizer](../README.md) work independently on the same
photo folder. The reviewer writes one file per person. Collect reads the
saved scores and copies selected originals. Both programs share the date
cache. No server, database setup or account is required.

## Build and run

Start in the directory containing `Cargo.toml`. Use Rust 1.95 or newer with
Cargo, rustfmt, Clippy and a native linker. On Windows with the MSVC toolchain,
install the **Desktop development with C++** workload and Windows SDK from
Visual Studio Build Tools. The commands below use PowerShell.

```powershell
cargo build --release --locked
cargo run --release --locked --bin picfavr -- testdata
cargo run --release --locked --bin picfavr-collect -- testdata
```

Supply your own `testdata/` folder with copies of a few photos. Omit
`-- testdata` to test startup without arguments: both programs should show
an empty window with a title bar and **Open folder…** button. Check that
`Ctrl+O` opens the picker. Both programs can write to the selected
folder. Use a separate, disposable destination for copy tests.

## Windows startup checks

Run these commands from `target\release` in a fresh PowerShell window.
Both programs default to Direct3D 12. To check for an existing override
and test the default, run each line separately:

```powershell
$env:WGPU_BACKEND
Remove-Item Env:WGPU_BACKEND -ErrorAction SilentlyContinue
.\picfavr.exe
```

For comparison, set `$env:WGPU_BACKEND = 'gl'` and launch the executable
again from the same shell to try OpenGL. Substitute `picfavr-collect.exe`
to check Collect. Close the shell to discard these environment changes.

If a window fails to open, record the error from the native dialog.
A driver crash can terminate the process before any dialog appears.
Use **Win+R** → `perfmon /rel` to find the faulting module and exception
code in Windows Reliability Monitor. To capture the process exit code,
run these two lines separately, waiting for the program to exit:

```powershell
$p = Start-Process .\picfavr.exe -Wait -PassThru
'0x{0:X8}' -f $p.ExitCode
```

## Check the workflow

1. Start with a fresh folder containing a camera photo and a PNG without EXIF.
   Open it in the reviewer. Check the dates and
   the creation of `picfavr/.filecache.json` inside the folder.
2. As Alice, rotate the first photo with `R`, then press `1` using the
   default convention. Save and exit. Reopen as Bob, choose **5 is best**
   and press `5` on the same photo. Save and exit.
3. Open Collect. Expect two reviewers and an average of five stars for that
   photo. The cache should produce no ratings warning. Select the photo,
   sort by date and copy it. Check that the copy matches the original.

## Verify a change

```powershell
cargo fmt --check
cargo clippy --release --locked --all-targets -- -D warnings
cargo test --release --locked
cargo build --release --locked
```

`--locked` keeps Cargo from changing dependency versions in `Cargo.lock`.
The standard tests create their own fixtures. With at least one supported
photo directly in `testdata/`, run the full suite including local decoding:

```powershell
cargo test --release --locked -- --include-ignored
```

Keep personal photos, reviewer files, caches and build output out of commits.
Git ignores `/testdata/` and `/target/`. Check `git status --short` and
`git diff --cached` before publishing. Git records the author's name and
email in each commit. Check `git var GIT_AUTHOR_IDENT` before committing
if you want to use a GitHub [no-reply address](https://docs.github.com/en/account-and-profile/how-tos/email-preferences/setting-your-commit-email-address).
Check logs and screenshots for personal filenames, names and paths before sharing them.

## Find the right code

- [Architecture](architecture.md) explains the design decisions and traces
  navigation, saving and copying. The [source map](source-files.md) links
  each responsibility to its Rust file.
- [Rust project layout](rust-layout.md) explains Cargo targets, modules,
  focused tests and how to browse private items in Rustdoc.
- [Rating conventions](rating-vs-ranking.md), [reviewer files](saving-strategy.md)
  and [the cache](metadata-cache.md) describe what the two programs share.
- [Roadmap](../specs/roadmap.md) lists outstanding validation and distribution work.
