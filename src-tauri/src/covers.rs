//! Cover thumbnails stored as small JPEGs in the app data directory.

use crate::error::AppResult;
use image::imageops::FilterType;
use std::path::{Path, PathBuf};

pub fn book_cover_path(dir: &Path, id: i64) -> PathBuf {
    dir.join(format!("b{id}.jpg"))
}

pub fn collection_cover_path(dir: &Path, id: i64) -> PathBuf {
    dir.join(format!("c{id}.jpg"))
}

/// Decode any supported image, scale it to thumbnail size and write it atomically.
pub fn save(dest: &Path, bytes: &[u8]) -> AppResult<()> {
    let img = image::load_from_memory(bytes)?;
    let img = if img.width() > 600 || img.height() > 900 { img.resize(600, 900, FilterType::Lanczos3) } else { img };
    let rgb = image::DynamicImage::ImageRgb8(img.to_rgb8());
    let tmp = dest.with_extension("tmp");
    {
        let mut f = std::io::BufWriter::new(std::fs::File::create(&tmp)?);
        let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut f, 86);
        rgb.write_with_encoder(enc)?;
    }
    std::fs::rename(&tmp, dest)?;
    Ok(())
}

pub fn remove(path: &Path) {
    let _ = std::fs::remove_file(path);
}

#[cfg(test)]
mod tests {
    #[test]
    fn saves_and_scales() {
        let dir = tempfile::tempdir().unwrap();
        let mut png = vec![];
        image::DynamicImage::new_rgb8(1200, 1800)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let dest = super::book_cover_path(dir.path(), 1);
        super::save(&dest, &png).unwrap();
        let img = image::open(&dest).unwrap();
        assert_eq!((img.width(), img.height()), (600, 900));
        assert!(super::save(&dest, b"not an image").is_err());
    }
}
