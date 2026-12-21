//! Where theme files come from (embedded in the exe, or a folder on disk) and image decoding.

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::error::ThemeError;

/// Files of one theme.
#[derive(Debug)]
pub enum ThemeRoot {
    /// Embedded with `include_bytes!`: `(relative path, bytes)`.
    Bundled(&'static [(&'static str, &'static [u8])]),
    /// A folder on disk.
    Dir(PathBuf),
}

impl ThemeRoot {
    pub fn read(&self, rel: &str) -> std::io::Result<Cow<'static, [u8]>> {
        match self {
            ThemeRoot::Bundled(files) => files
                .iter()
                .find(|(p, _)| p.eq_ignore_ascii_case(rel))
                .map(|(_, b)| Cow::Borrowed(*b))
                .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "not embedded")),
            ThemeRoot::Dir(d) => std::fs::read(d.join(rel)).map(Cow::Owned),
        }
    }
}

/// A reference to one image file inside a [`ThemeRoot`], with its pixel size.
#[derive(Clone, Debug)]
pub struct ImageSource {
    pub root: Arc<ThemeRoot>,
    pub path: String,
    pub size: [u32; 2],
    /// Name used in error messages / texture names.
    pub owner: String,
}

impl ImageSource {
    /// Open the file and read only its header to learn the size.
    pub fn probe(
        root: &Arc<ThemeRoot>,
        owner: &str,
        path: &str,
    ) -> Result<ImageSource, ThemeError> {
        let bytes = root.read(path).map_err(|source| ThemeError::Io {
            theme: owner.to_owned(),
            file: path.to_owned(),
            source,
        })?;
        let size = if super::svg::is_svg_path(path) {
            super::svg::parse(&bytes).map(|t| super::svg::image_size(&t))
        } else {
            probe_size(&bytes)
        }
        .map_err(|message| ThemeError::Image {
            theme: owner.to_owned(),
            file: path.to_owned(),
            message,
        })?;
        Ok(ImageSource {
            root: root.clone(),
            path: path.to_owned(),
            size,
            owner: owner.to_owned(),
        })
    }

    /// Fully decode to RGBA8.
    pub fn decode(&self) -> Result<image::RgbaImage, ThemeError> {
        let bytes = self
            .root
            .read(&self.path)
            .map_err(|source| ThemeError::Io {
                theme: self.owner.clone(),
                file: self.path.clone(),
                source,
            })?;
        if super::svg::is_svg_path(&self.path) {
            return super::svg::decode_image(&bytes).map_err(|message| ThemeError::Image {
                theme: self.owner.clone(),
                file: self.path.clone(),
                message,
            });
        }
        image::load_from_memory(&bytes)
            .map(|i| i.to_rgba8())
            .map_err(|e| ThemeError::Image {
                theme: self.owner.clone(),
                file: self.path.clone(),
                message: e.to_string(),
            })
    }
}

pub fn probe_size(bytes: &[u8]) -> Result<[u32; 2], String> {
    let r = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let (w, h) = r.into_dimensions().map_err(|e| e.to_string())?;
    if w == 0 || h == 0 {
        return Err("image is empty".into());
    }
    Ok([w, h])
}

/// Extensions (lower case) the loader accepts for plain image files. SVG files are drawn at
/// [`super::svg::IMAGE_SIDE`] pixels. The original also accepted TIFF; that is not supported.
pub const IMAGE_EXTENSIONS: [&str; 7] = ["bmp", "jpeg", "png", "gif", "jpg", "svg", "svgz"];

pub fn is_image_file(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| IMAGE_EXTENSIONS.iter().any(|x| x.eq_ignore_ascii_case(e)))
}
