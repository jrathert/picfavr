# Saving and recovery

## Reviewer files

Each reviewer uses a unique name in a photo folder. Names beginning with a
dot are reserved for internal files such as the [date cache](metadata-cache.md).
Collect counts each valid reviewer file once, so keep backup copies outside
`picfavr/` to avoid counting the same votes twice. For example, Alice's
ratings for `FamilyHoliday` are stored in `FamilyHoliday/picfavr/Alice.json`:

```json
{
  "format": "PicFavr",
  "version": 1,
  "input_mode": "one_is_best",
  "ratings": {
    "IMG_001.HEIC": 5,
    "IMG_002.JPG": 3
  }
}
```

`version` identifies the JSON schema. `input_mode` is `one_is_best` by
default or `five_is_best`. Both [keyboard conventions](rating-vs-ranking.md)
store integer star counts from 1 to 5. Clearing a rating removes its entry.

Filenames must match exactly. A renamed photo appears unrated. Entries for
missing photos remain in the file in case the photos return, but do not
count toward progress or appear in Collect.

## When PicFavr writes

Changes to scores and preferences take effect in memory. To limit writes in
synced folders, PicFavr saves at the earlier of two deadlines:

- **5 seconds after the latest edit** when the reviewer pauses.
- **60 seconds after the first unsaved edit** during continuous rating.

For example, edits at seconds 0, 2 and 4 produce one save around second 9.
Browsing and repeating a score leave the deadline unchanged.

`Ctrl+S` (`Cmd+S` on macOS) requests an immediate save. PicFavr also saves
pending edits before opening the folder picker or exiting normally. It creates
the reviewer file on the first write. With no pending changes it skips writing.

**Saved** means no pending local changes. OneDrive handles uploads separately.
Use one device per reviewer at a time and allow sync to finish before switching.
A crash can lose the current batch. Sleep, blocked I/O or a failed save can
delay the next write.

## File protection and recovery

PicFavr validates the JSON before accepting edits. To save, it writes a
temporary file in the same folder, flushes it to disk and compares the current
destination with the bytes it last read or saved. If they match, it atomically
replaces the file. A first save refuses to overwrite a newly appeared file.
This check cannot prevent simultaneous writes across devices or merge them.

If **Save failed** appears, PicFavr keeps edits in memory and pauses reviewing.
Resolve the cause, such as a file lock, then choose **Retry save**. Repeat any
interrupted folder change or exit after the retry succeeds.

If the file changed externally, preserve a copy of it before restoring the
original and retrying. To keep the disk version instead, choose **Discard
unsaved ratings and quit**. This loses the pending batch.
