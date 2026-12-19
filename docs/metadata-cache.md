# Photo dates and the shared cache

Both programs scan the selected folder in the background. The status bar
shows **Loading files…** until the dates are ready. Sorting uses the first
valid value in this order:

1. EXIF `DateTimeOriginal` (`exif_original`).
2. EXIF `DateTimeDigitized` (`exif_digitized`).
3. Filesystem modification time (`file_modified`).

Camera times use the clock shown on the camera, without time zone conversion.
The filesystem fallback uses local time on the computer that builds the entry.
Dates sort to the second, with filename breaking ties. Undated files come last
and show a dash. English uses `2024-01-02 03:04:05`; German uses `02.01.2024 03:04:05`.

## What goes on disk

Both programs create `picfavr/` as needed and store the cache there as
`.filecache.json`. Collect skips files beginning with a dot when reading
[reviewer files](saving-strategy.md). Example cache:

```json
{
  "format": "PicFavrCache",
  "version": 1,
  "photos": {
    "IMG_001.HEIC": {
      "taken_at": "2024-01-02T03:04:05",
      "source": "exif_original",
      "modified": "2024-01-02T03:04:07Z",
      "size": 2000000
    }
  }
}
```

Each scan checks the exact filename, modification timestamp in UTC (including
available fractions of a second) and size in bytes. Matching entries need no
image reads for sorting, even for photos without EXIF dates. New or changed
files get a fresh lookup. Removed files drop out of the index. A temporary
read failure allows a fallback for this session and a retry on the next scan.

## Recovery

The scanner writes a changed index once, using a temporary file and atomic
replacement. Concurrent scans can replace each other's results; the next scan
checks the entries again. If writing fails, the current list still works.

Missing or malformed caches are rebuilt automatically. If an edit preserves
both size and modification time, delete `picfavr/.filecache.json` and reopen the
folder to force a fresh scan. This leaves photos and ratings intact.
