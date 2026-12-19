# Rating vs. ranking: what does pressing 1 mean?

Someone thinking of first place or a German school grade may press `1` for a
favorite. Someone counting stars may press `5` for the same photo. PicFavr
accepts both conventions. A ranking orders photos relative to each other;
a rating scores each photo independently. Any number of photos can earn five stars.

## Choose the best key

Enter your name in the reviewer dialog, then choose a preference before selecting
**Start review**. The status bar shows `1 = Best` or `5 = Best` as a reminder.
The choice is independent of the interface language.

| Key | 1 is best (default) | 5 is best |
| --- | --- | --- |
| `1` | 5 stars | 1 star |
| `2` | 4 stars | 2 stars |
| `3` | 3 stars | 3 stars |
| `4` | 2 stars | 4 stars |
| `5` | 1 star | 5 stars |
| `0` | Clear and stay | Clear and stay |

To switch, reopen the folder with `Ctrl+O` (`Cmd+O` on macOS), enter the same
name and select the other option. The change applies to future key presses.
Previously rated photos keep their stars.

## One scale for all reviewers

PicFavr converts a key to stars once, when you rate a photo. In the default
mode, `6 - key` reverses the five rating keys. Zero bypasses that formula.
For example, if Alice presses `1` in the default mode and Bob presses `5` in
star mode, both files store `5`. PicFavr Collect reads those scores directly.
Applying the conversion again would reverse Alice's scores.

The [reviewer file](saving-strategy.md) stores `input_mode` alongside the
ratings, so the preference belongs to one reviewer in one folder.
