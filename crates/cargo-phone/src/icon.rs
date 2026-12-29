use std::{fs, path::Path};

use anyhow::{Context, Result, bail};
use image::{DynamicImage, GenericImageView, imageops::FilterType};

/// The smallest icon the App Store accepts.
const MINIMUM: u32 = 1024;

/// A square app icon that can be saved in the sizes each platform wants.
#[derive(Debug)]
pub(crate) struct AppIcon {
    image: DynamicImage,
}

impl AppIcon {
    pub(crate) fn open(path: &Path) -> Result<Self> {
        let image =
            image::open(path).with_context(|| format!("opening the icon {}", path.display()))?;
        let (width, height) = image.dimensions();
        if width != height || width < MINIMUM {
            bail!(
                "the icon {} is {width} × {height}; it should be square and at least {MINIMUM} wide",
                path.display()
            );
        }
        Ok(Self { image })
    }

    pub(crate) fn save(&self, size: u32, path: &Path) -> Result<()> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        self.image
            .resize_exact(size, size, FilterType::Lanczos3)
            .save(path)
            .with_context(|| format!("saving {}", path.display()))
    }

    pub(crate) fn save_catalog_icon(&self, path: &Path) -> Result<()> {
        let pixels = self
            .image
            .resize_exact(MINIMUM, MINIMUM, FilterType::Lanczos3);
        if pixels.color().has_alpha() && pixels.pixels().any(|(_, _, pixel)| pixel[3] != 255) {
            bail!("the iOS app icon must not contain transparency");
        }
        pixels.to_rgb8().save(path).context("writing the iOS icon")
    }

    /// The color in the corner, for the area around the icon on Android.
    pub(crate) fn background(&self) -> String {
        let [red, green, blue, _] = self.image.get_pixel(0, 0).0;
        format!("#{red:02x}{green:02x}{blue:02x}")
    }
}
