//! Read camera wall-clock times without decoding the photo's pixels.

use chrono::NaiveDateTime;
use exif::{In, Tag, Value};
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{self, BufReader},
    path::{Path, PathBuf},
};

/// A supported file and the best available date for display and sorting.
pub struct Photo {
    /// Full path as found during the directory scan.
    pub path: PathBuf,
    /// Camera time or local modification time. Undated files sort last.
    pub taken_at: Option<NaiveDateTime>,
}

/// Record how the cache obtained a date, including the filesystem fallback.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Source {
    ExifOriginal,
    ExifDigitized,
    FileModified,
}

/// Unusable metadata is a normal cacheable miss. I/O failures should be retried.
pub(crate) fn capture(path: &Path) -> io::Result<Option<(NaiveDateTime, Source)>> {
    let mut input = BufReader::new(File::open(path)?);
    let data = match exif::Reader::new()
        .continue_on_error(true)
        .read_from_container(&mut input)
        .or_else(|e| e.distill_partial_result(|_| {}))
    {
        Ok(data) => data,
        Err(exif::Error::Io(e)) if e.kind() != io::ErrorKind::UnexpectedEof => return Err(e),
        Err(_) => return Ok(None),
    };
    Ok([
        (Tag::DateTimeOriginal, Source::ExifOriginal),
        (Tag::DateTimeDigitized, Source::ExifDigitized),
    ]
    .into_iter()
    .find_map(|(tag, source)| {
        let Value::Ascii(values) = &data.get_field(tag, In::PRIMARY)?.value else {
            return None;
        };
        let raw = std::str::from_utf8(values.first()?).ok()?;
        let time = NaiveDateTime::parse_from_str(raw.trim(), "%Y:%m:%d %H:%M:%S").ok()?;
        Some((time, source))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Construct a JPEG APP1 segment with two ASCII fields in the EXIF subdirectory.
    #[test]
    fn original_precedes_digitized_unless_invalid() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("photo.jpg");
        for (day, expected) in [("28", Source::ExifOriginal), ("31", Source::ExifDigitized)] {
            let mut segment =
                b"Exif\0\0II\x2a\0\x08\0\0\0\x01\0\x69\x87\x04\0\x01\0\0\0\x1a\0\0\0\0\0\0\0\x02\0"
                    .to_vec();
            for (tag, offset) in [(3, 56), (4, 76)] {
                segment.extend([tag, 0x90, 2, 0, 20, 0, 0, 0, offset, 0, 0, 0]);
            }
            segment.extend([0; 4]);
            segment.extend(format!("2025:02:{day} 10:00:00\0").bytes());
            segment.extend(b"2025:03:01 11:00:00\0");
            let mut jpeg = vec![0xff, 0xd8, 0xff, 0xe1];
            jpeg.extend(((segment.len() + 2) as u16).to_be_bytes());
            jpeg.extend(segment);
            jpeg.extend([0xff, 0xd9]);
            std::fs::write(&path, jpeg).unwrap();
            assert_eq!(capture(&path).unwrap().unwrap().1, expected);
        }
    }
}
