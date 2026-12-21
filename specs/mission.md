# PicFavr mission

Help a family choose photos for a calendar or yearbook from a shared folder. Each person can
rate photos at their own pace. The organizer can compare the results and copy
favorites without editing the originals.

## Scope

- **PicFavr** starts in a normal window and presents JPEG, PNG and HEIC/HEIF
  photos in chronological order. Reviewers can toggle full screen with `F11`,
  browse, temporarily rotate a photo, and assign, revise
  or clear scores with the keyboard.
- **Personal ratings** belong to one reviewer and one folder. Each reviewer
  chooses a key convention. Five stars always represents the highest rating.
  Autosave protects progress and reports failures.
- **PicFavr Collect** combines saved ratings by filename. The organizer can
  sort, preview, select and copy photos, with confirmation before overwriting.

Both programs share a [date cache](../docs/metadata-cache.md) and use
German for German system locales and English otherwise.

## Working assumptions

- A typical folder holds 100–200 photos. There is no fixed photo count limit.
- Photos are available locally, including in folders synced by OneDrive.
  Camera clocks are reasonably accurate; PicFavr does not correct clock drift.
- Reviewers trust each other. Names identify rating files without authentication.
  Each person uses a unique name and one device at a time.
- Collect works from a snapshot. Reopen the folder after saves and sync finish.

See the [user guide](../README.md) for controls and the [roadmap](roadmap.md)
for validation and distribution plans.
