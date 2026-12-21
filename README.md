# PicFavr 0.7.1

Rate photos independently, then compare scores and copy the family favorites.
Both programs work on one folder of JPEG, PNG and HEIC/HEIF photos. They skip
subfolders and leave the source photos untouched.

| Windows executable | Who uses it | What it does |
| --- | --- | --- |
| `picfavr.exe` | Each reviewer | View photos and assign stars |
| `picfavr-collect.exe` | The organizer | Compare saved ratings and copy selected originals |

Double-click either program to open an empty, resizable window. Click
**Open folder…** or press `Ctrl+O` to choose a folder. You can also pass
a folder path as the only argument to open it directly. Reviewers need
only `picfavr.exe`.

**Working on the code?** Start with the [developer guide](docs/development.md)
for setup, verification and a short walkthrough of both programs.

Both programs use German when the system's preferred language is German and
English otherwise. Collect displays averages as `4,67` in German and `4.67`
in English. The controls below use the English labels.

## Inside a photo folder

```text
FamilyHoliday/
├── IMG_001.HEIC
├── IMG_002.JPG
├── Screenshot.png
└── picfavr/
    ├── Alice.json
    ├── Bob.json
    └── .filecache.json
```

Back up the photos and each reviewer's JSON file. Both programs share the
[date cache](docs/metadata-cache.md). You can delete just `.filecache.json`
to rebuild it the next time you open the folder.

## Rate photos

Enter a unique name without a leading dot. Use the same name to reload your
ratings. PicFavr always starts with the oldest photo and shows its date
and time in the status bar. It uses
the camera's capture time, then the digitization time, then the file's last
modification time. Equal dates are sorted by filename.

**Press `1` for five stars by default.** Choose **5 is best** in the reviewer
dialog if you prefer to type the star count. The status bar shows your choice.
See [Rating vs. ranking](docs/rating-vs-ranking.md) for the full mapping.

| Key | Action |
| --- | --- |
| `1`–`5` | Rate the displayed photo and advance |
| `0` | Clear the rating and stay on the photo |
| `←` / `→` | Browse without rating, wrapping at either end |
| `R` / `Shift+R` | Rotate the view 90° clockwise / counterclockwise |
| `Ctrl+S` | Save pending changes |
| `Ctrl+O` | Open another folder |
| `F11` | Toggle full screen |
| `Esc` | Exit |

Rotation applies only to the current view. Four turns restore the starting
orientation. Navigating away resets it. Photo files, metadata and ratings
remain unchanged.

PicFavr saves to `picfavr/<name>.json` inside the photo folder after 5 seconds
without edits or 60 seconds of continuous edits, whichever comes first. It also
saves before changing folders or exiting normally.

For a synced folder, use one device per reviewer at a time. **Saved** means
no local edits are pending. Let sync finish before switching devices or collecting
results. See [Saving and recovery](docs/saving-strategy.md).

## Collect favorites

1. Open the photo folder in **PicFavr Collect**. The highest averages appear
   first, with ties sorted by most ratings, oldest date and then filename.
   Only actual ratings count. A dash in **Average** means nobody rated the photo.
   Click **Date taken** for chronological order or any other heading to sort.
2. Hover over a filename for a preview. Click a row to select or clear it.
   Shift-click extends that choice across a range. Sorting preserves selections.
   Use `Ctrl+A` to select all or the header checkbox to select or clear all.
3. Press `C` or click **Copy selected…** and choose a different folder.
   Confirm once to replace matching files. Collect copies the original bytes,
   reports failures and keeps your selection.

Collect reads a snapshot of saved ratings. Reopen the folder to refresh it.
On macOS, use `Cmd` for the `Ctrl` shortcuts in both programs.

## Startup troubleshooting

Both programs use Direct3D 12 by default on Windows. If an error dialog
appears, keep the technical details for troubleshooting. If the program
closes silently, see [Windows startup checks](docs/development.md#windows-startup-checks).

## Build and explore

With Rust 1.95 or newer and a native linker, run `cargo build --release --locked`.
Both executables are in `target/release/`.

- [Mission](specs/mission.md) · [Tech stack](specs/techstack.md) · [Roadmap](specs/roadmap.md)
- [Architecture](docs/architecture.md) · [Source file guide](docs/source-files.md) · [Rust project layout and commands](docs/rust-layout.md)
