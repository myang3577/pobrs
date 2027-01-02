//! The UI images of the game: `Art/UIImages1.txt` names each image and its rectangle of a
//! texture, as upstream `AssetSheets.parseUIImages` reads it.

use std::collections::{BTreeMap, HashMap};

use pob_game_files::GameFiles;

use super::textures::read_texture;
use crate::assets::dds::{RgbaImage, crop_rgba};

const UI_IMAGES_PATH: &str = "Art/UIImages1.txt";
/// The same list for the pictures of the divination cards (`PoE` 1).
const CARD_IMAGES_PATH: &str = "Art/UIDivinationImages.txt";

/// A rectangle of a texture, with inclusive pixel bounds as the file gives them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UiImage {
    /// The `DDS` texture, such as
    /// `Art/Textures/Interface/2D/2DArt/UIImages/InGame/VaalItemIcon.dds`.
    pub(crate) texture: String,
    pub(crate) left: u32,
    pub(crate) top: u32,
    pub(crate) right: u32,
    pub(crate) bottom: u32,
}

impl UiImage {
    /// Returns `[x, y, width, height]` for this inclusive rectangle, or `None` if inverted.
    pub(crate) fn rect(&self) -> Option<[u32; 4]> {
        let width = self.right.checked_sub(self.left)?.checked_add(1)?;
        let height = self.bottom.checked_sub(self.top)?.checked_add(1)?;
        Some([self.left, self.top, width, height])
    }

    /// Crops the image out of its decoded texture.
    pub(crate) fn crop(&self, texture: &RgbaImage) -> Result<RgbaImage, String> {
        let (width, height) = (
            self.right.checked_sub(self.left),
            self.bottom.checked_sub(self.top),
        );
        let (Some(width), Some(height)) = (width, height) else {
            return Err(format!(
                "{}: the UI image rectangle is inverted",
                self.texture
            ));
        };
        crop_rgba(texture, self.left, self.top, width + 1, height + 1)
            .map_err(|err| format!("{}: {err}", self.texture))
    }
}

/// The UI images, keyed by lowercase name (for example
/// `art/2dart/uiimages/ingame/vaalitemicon`).
pub(crate) struct UiImages(BTreeMap<String, UiImage>);

impl UiImages {
    /// Reads `Art/UIImages1.txt` of the install.
    pub(crate) fn read(files: &GameFiles) -> Result<Self, String> {
        Self::read_list(files, UI_IMAGES_PATH)
    }

    /// Reads the pictures of the divination cards.
    pub(crate) fn read_cards(files: &GameFiles) -> Result<Self, String> {
        Self::read_list(files, CARD_IMAGES_PATH)
    }

    fn read_list(files: &GameFiles, path: &str) -> Result<Self, String> {
        let data = files
            .read(path)
            .map_err(|err| format!("failed to read {path}: {err}"))?;
        let body = data.strip_prefix(&[0xFF, 0xFE]).unwrap_or(&data);
        let units: Vec<u16> = body
            .as_chunks::<2>()
            .0
            .iter()
            .map(|unit| u16::from_le_bytes(*unit))
            .collect();
        let text =
            String::from_utf16(&units).map_err(|err| format!("{path} is not UTF-16: {err}"))?;
        Self::parse(&text)
    }

    /// Parses lines of `"<name>" "<texture>" <left> <top> <right> <bottom>`.
    pub(crate) fn parse(text: &str) -> Result<Self, String> {
        let mut images = BTreeMap::new();
        for line in text.lines().filter(|line| !line.trim().is_empty()) {
            let (name, image) = parse_line(line)
                .ok_or_else(|| format!("{UI_IMAGES_PATH}: invalid line '{line}'"))?;
            images.insert(name.to_lowercase(), image);
        }
        Ok(Self(images))
    }

    /// The image `name`, in any letter case.
    pub(crate) fn get(&self, name: &str) -> Option<&UiImage> {
        self.0.get(&name.to_lowercase())
    }

    /// The rectangle of `texture` that its UI images show, or `None` if it has none or they
    /// differ. Upstream crops a texture to it (`uiImageRects`).
    pub(crate) fn texture_rect(&self, texture: &str) -> Option<&UiImage> {
        let mut found: Option<&UiImage> = None;
        for image in self
            .0
            .values()
            .filter(|image| image.texture.eq_ignore_ascii_case(texture))
        {
            match found {
                None => found = Some(image),
                Some(first) => {
                    let same = (first.left, first.top, first.right, first.bottom)
                        == (image.left, image.top, image.right, image.bottom);
                    if !same {
                        return None;
                    }
                }
            }
        }
        found
    }

    /// Pre-indexed map of lowercased texture path to the unique `[x, y, w, h]` rectangle shared by
    /// all UI image entries referencing that texture (matching upstream `uiImageRects`).
    pub(crate) fn texture_rects(&self) -> HashMap<String, [u32; 4]> {
        let mut by_path: HashMap<String, Option<[u32; 4]>> = HashMap::new();
        for image in self.0.values() {
            let Some(rect) = image.rect() else {
                continue;
            };
            let key = image.texture.to_ascii_lowercase();
            match by_path.get_mut(&key) {
                None => {
                    by_path.insert(key, Some(rect));
                }
                Some(existing @ Some(_)) if *existing != Some(rect) => {
                    *existing = None;
                }
                Some(_) => {}
            }
        }
        by_path
            .into_iter()
            .filter_map(|(k, v)| Some((k, v?)))
            .collect()
    }

    /// Reads the image `name` from its texture.
    pub(crate) fn read_image(&self, files: &GameFiles, name: &str) -> Result<RgbaImage, String> {
        let image = self
            .get(name)
            .ok_or_else(|| format!("{UI_IMAGES_PATH} has no image '{name}'"))?;
        let texture = read_texture(files, &image.texture)?.require(&image.texture)?;
        image.crop(&texture)
    }
}

fn parse_line(line: &str) -> Option<(&str, UiImage)> {
    let mut quoted = line.split('"');
    let (_, name, _, texture, numbers) = (
        quoted.next()?,
        quoted.next()?,
        quoted.next()?,
        quoted.next()?,
        quoted.next()?,
    );
    let numbers: Vec<u32> = numbers
        .split_whitespace()
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    let [left, top, right, bottom] = numbers[..] else {
        return None;
    };
    let image = UiImage {
        texture: texture.to_owned(),
        left,
        top,
        right,
        bottom,
    };
    Some((name, image))
}

#[cfg(test)]
mod tests {
    use super::UiImages;
    use crate::assets::dds::RgbaImage;

    const TEXT: &str = "\"Art/A\" \"Art/a.dds\" 1 0 2 1\n\
        \"Art/B\" \"Art/b.dds\" 0 0 1 1\n\
        \"Art/B2\" \"Art/B.dds\" 0 0 2 2\n\
        \"Art/C\" \"Art/c.dds\" 0 0 3 3\n\
        \"Art/C2\" \"Art/c.dds\" 0 0 3 3\n";

    #[test]
    fn images_crop_their_inclusive_rectangle() -> Result<(), String> {
        let images = UiImages::parse(TEXT)?;
        let image = images.get("art/a").ok_or("no Art/A")?;
        let texture = RgbaImage {
            width: 3,
            height: 2,
            pixels: (0..24).collect(),
        };
        let cropped = image.crop(&texture)?;
        assert_eq!((cropped.width, cropped.height), (2, 2));
        assert_eq!(cropped.pixels[..4], [4, 5, 6, 7]);
        Ok(())
    }

    #[test]
    fn textures_with_differing_rectangles_have_no_rectangle() -> Result<(), String> {
        let images = UiImages::parse(TEXT)?;
        assert!(images.texture_rect("art/b.dds").is_none());
        let shared = images.texture_rect("Art/c.dds").ok_or("no c rectangle")?;
        assert_eq!(shared.right, 3);
        assert!(images.texture_rect("Art/d.dds").is_none());
        Ok(())
    }

    #[test]
    fn invalid_lines_fail() {
        assert!(UiImages::parse("\"Art/A\" \"Art/a.dds\" 1 2\n").is_err());
    }
}
