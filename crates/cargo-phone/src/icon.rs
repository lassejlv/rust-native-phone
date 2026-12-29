use std::{
    cell::{RefCell, RefMut},
    collections::HashMap,
    fs,
    io::Cursor,
    path::Path,
};

use anyhow::{Context, Result, bail};
use image::{DynamicImage, GenericImageView, ImageFormat, imageops::FilterType};

/// The smallest icon the App Store accepts.
const MINIMUM: u32 = 1024;

/// Only keep one source and its renditions, for the lifetime of the current project.
#[derive(Debug, Default)]
pub(crate) struct IconCache(RefCell<Option<AppIcon>>);

impl IconCache {
    pub(crate) fn open(&self, path: &Path) -> Result<RefMut<'_, AppIcon>> {
        let source =
            fs::read(path).with_context(|| format!("reading the icon {}", path.display()))?;
        let mut cache = self.0.borrow_mut();
        if cache.as_ref().is_none_or(|icon| icon.source != source) {
            *cache = Some(AppIcon::decode(path, source)?);
        }
        Ok(RefMut::map(cache, |icon| {
            icon.as_mut().expect("decoded icon")
        }))
    }
}

#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq)]
enum Rendition {
    Android(u32),
    Catalog,
}

/// A square app icon that can be saved in the sizes each platform wants.
#[derive(Debug)]
pub(crate) struct AppIcon {
    source: Vec<u8>,
    image: DynamicImage,
    rendered: HashMap<Rendition, Vec<u8>>,
}

impl AppIcon {
    fn decode(path: &Path, source: Vec<u8>) -> Result<Self> {
        let image = image::load_from_memory(&source)
            .with_context(|| format!("opening the icon {}", path.display()))?;
        let (width, height) = image.dimensions();
        if width != height || width < MINIMUM {
            bail!(
                "the icon {} is {width} × {height}; it should be square and at least {MINIMUM} wide",
                path.display()
            );
        }
        Ok(Self {
            image,
            source,
            rendered: HashMap::new(),
        })
    }

    pub(crate) fn save(&mut self, size: u32, path: &Path) -> Result<()> {
        self.write(Rendition::Android(size), path)
    }

    pub(crate) fn save_catalog_icon(&mut self, path: &Path) -> Result<()> {
        self.write(Rendition::Catalog, path)
    }

    fn write(&mut self, rendition: Rendition, path: &Path) -> Result<()> {
        let bytes = match self.rendered.entry(rendition) {
            std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::hash_map::Entry::Vacant(entry) => {
                let size = match rendition {
                    Rendition::Catalog => MINIMUM,
                    Rendition::Android(size) => size,
                };
                let mut pixels = self.image.resize_exact(size, size, FilterType::Lanczos3);
                if rendition == Rendition::Catalog {
                    if pixels.color().has_alpha()
                        && pixels.pixels().any(|(_, _, pixel)| pixel[3] != 255)
                    {
                        bail!("the iOS app icon must not contain transparency");
                    }
                    pixels = DynamicImage::ImageRgb8(pixels.into_rgb8());
                }
                let mut png = Cursor::new(Vec::new());
                pixels.write_to(&mut png, ImageFormat::Png)?;
                entry.insert(png.into_inner())
            }
        };
        if fs::read(path).is_ok_and(|current| current == *bytes) {
            return Ok(());
        }
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(path, bytes).with_context(|| format!("saving {}", path.display()))
    }

    /// The color in the corner, for the area around the icon on Android.
    pub(crate) fn background(&self) -> String {
        let [red, green, blue, _] = self.image.get_pixel(0, 0).0;
        format!("#{red:02x}{green:02x}{blue:02x}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reused_icons_repair_missing_outputs_and_recheck_the_source() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("icon.png");
        let output = dir.path().join("scaled.png");
        let cache = IconCache::default();
        let image = image::RgbaImage::from_pixel(MINIMUM, MINIMUM, image::Rgba([1, 2, 3, 0]));
        image.save(&path)?;
        cache.open(&path)?.save(48, &output)?;
        let first = fs::read(&output)?;
        fs::remove_file(&output)?;
        cache.open(&path)?.save(48, &output)?;
        assert_eq!(fs::read(&output)?, first);
        assert!(cache.open(&path)?.save_catalog_icon(&output).is_err());
        fs::write(&path, "no longer an image")?;
        assert!(cache.open(&path).is_err());
        Ok(())
    }
}
