//! Photo discovery and decoding for the full-screen viewer and hover previews.
//! Each [`Request`] has its own reply channel so callers can ignore stale results.

use crate::language::current;
use std::fs::{self, File};
use std::io::{self, BufReader};
use std::path::{Path, PathBuf};

use eframe::egui::{ColorImage, Context};
use image::{DynamicImage, ImageBuffer, ImageDecoder, ImageReader};
use std::sync::mpsc::{self, Sender};
use zune_heic::{HeifDecoder, zune_core::colorspace::ColorSpace};

/// Decoded pixels ready for texture creation, or a displayable error message.
pub type Preview = Result<ColorImage, String>;

/// One asynchronous decoding request sent to the worker returned by [`loader`].
pub struct Request {
    /// Owned path so the caller can change folders while decoding continues.
    pub path: PathBuf,
    /// Upper bound in pixels for the longer edge, preserving aspect ratio.
    pub max_side: u32,
    /// The caller keeps the matching receiver for as long as it needs this image.
    pub reply: Sender<Preview>,
}

/// Start a decoder for this window. Skip queued photos that the user
/// already moved past, and stop when the application drops the sender.
pub fn loader(ctx: Context) -> Sender<Request> {
    let (tx, rx) = mpsc::channel::<Request>();
    std::thread::spawn(move || {
        while let Ok(mut request) = rx.recv() {
            for newer in rx.try_iter() {
                request = newer;
            }
            let result = preview(&request.path, request.max_side).map_err(|e| e.to_string());
            if request.reply.send(result).is_ok() {
                ctx.request_repaint();
            }
        }
    });
    tx
}

/// Returns a lowercase extension for matching, or an empty string if absent.
/// Borrowing `&Path` lets the caller keep using the original path unchanged.
fn extension(path: &Path) -> String {
    path.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
}

/// Lists supported files directly inside `folder`, sorted by lowercase filename.
/// The returned `PathBuf` values own their paths, so they outlive the directory
/// iterator. Each `?` returns early if a filesystem operation fails.
pub fn scan(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let path = entry.path();
        if matches!(
            extension(&path).as_str(),
            "jpg" | "jpeg" | "png" | "heic" | "heif"
        ) && entry.file_type()?.is_file()
        {
            files.push(path);
        }
    }
    files.sort_by_cached_key(|p| p.file_name().unwrap().to_string_lossy().to_lowercase());
    Ok(files)
}

type DecodeResult<T> = Result<T, Box<dyn std::error::Error>>;

/// Decodes a photo into a common image type for both decoder libraries.
/// JPEG and PNG orientation is read before `from_decoder` takes ownership of
/// the decoder. The HEIF decoder applies its own rotation and mirroring.
fn decode(path: &Path) -> DecodeResult<DynamicImage> {
    if !matches!(extension(path).as_str(), "heic" | "heif") {
        let mut decoder = ImageReader::open(path)?.into_decoder()?;
        let orientation = decoder.orientation()?;
        let mut image = DynamicImage::from_decoder(decoder)?;
        image.apply_orientation(orientation);
        return Ok(image);
    }

    // HEIF container transforms are already applied by the decoder.
    let mut decoder = HeifDecoder::new(BufReader::new(File::open(path)?));
    let pixels = decoder.decode()?;
    let w = decoder
        .width()
        .ok_or(current().missing_width())?
        .try_into()?;
    let h = decoder
        .height()
        .ok_or(current().missing_height())?
        .try_into()?;
    let image = match decoder.colorspace() {
        Some(ColorSpace::RGB) => ImageBuffer::from_raw(w, h, pixels).map(DynamicImage::ImageRgb8),
        Some(ColorSpace::RGBA) => ImageBuffer::from_raw(w, h, pixels).map(DynamicImage::ImageRgba8),
        Some(ColorSpace::Luma) => ImageBuffer::from_raw(w, h, pixels).map(DynamicImage::ImageLuma8),
        Some(ColorSpace::LumaA) => {
            ImageBuffer::from_raw(w, h, pixels).map(DynamicImage::ImageLumaA8)
        }
        _ => return Err(current().color_space().into()),
    };
    image.ok_or_else(|| current().dimensions().into())
}

/// Prepare pixels for `egui`, shrinking oversized photos to `max_side`
/// while preserving their proportions. RGB images can be read directly; other
/// formats are converted to RGBA so transparent pixels keep their opacity.
pub fn preview(path: &Path, max_side: u32) -> DecodeResult<ColorImage> {
    let mut image = decode(path)?;
    if image.width().max(image.height()) > max_side {
        image = image.thumbnail(max_side, max_side);
    }
    let size = [image.width() as usize, image.height() as usize];
    Ok(match image {
        DynamicImage::ImageRgb8(rgb) => ColorImage::from_rgb(size, &rgb),
        other => ColorImage::from_rgba_unmultiplied(size, &other.into_rgba8()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Uses a temporary folder to check filtering and ordering. The empty JPEG
    /// also demonstrates that a recognized extension does not guarantee valid pixels.
    #[test]
    fn scan_filters_sorts_and_skips_directories() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        assert!(scan(root).unwrap().is_empty());
        fs::create_dir(root.join("folder.png")).unwrap();
        for name in [
            "folder.png/sub.jpg",
            "a.HEIC",
            "B.JPG",
            "c.png",
            "ratings.json",
        ] {
            File::create(root.join(name)).unwrap();
        }
        assert_eq!(
            scan(root).unwrap(),
            ["a.HEIC", "B.JPG", "c.png"].map(|s| root.join(s))
        );
        assert!(preview(&root.join("B.JPG"), 256).is_err());
    }

    /// Writes a landscape JPEG with a rotation tag and checks that its scaled
    /// preview has portrait dimensions. This test needs no personal photos.
    #[test]
    fn applies_jpeg_orientation_before_scaling() {
        use image::{ImageEncoder, codecs::jpeg::JpegEncoder};

        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("portrait.jpg");
        let mut encoder = JpegEncoder::new(File::create(&path).unwrap());
        // Little-endian TIFF header with a single orientation tag (6 = 90° clockwise).
        encoder
            .set_exif_metadata(vec![
                73, 73, 42, 0, 8, 0, 0, 0, 1, 0, 18, 1, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0, 0,
            ])
            .unwrap();
        encoder.encode_image(&image::RgbImage::new(40, 20)).unwrap();
        drop(encoder);
        assert_eq!(preview(&path, 16).unwrap().resolution(), [8, 16]);
    }

    /// Decodes every supported local sample. `#[ignore]` keeps this optional
    /// because the `testdata` directory is private to each developer.
    #[test]
    #[ignore = "requires local testdata photos"]
    fn local_photos() {
        let files = scan(Path::new("testdata")).unwrap();
        assert!(!files.is_empty());
        // Identify the sample by position so test logs omit personal filenames.
        for (index, file) in files.iter().enumerate() {
            let image = preview(file, 8192).unwrap_or_else(|e| panic!("Sample {}: {e}", index + 1));
            assert!(!image.pixels().is_empty());
        }
    }
}
