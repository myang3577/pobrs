//! Reads the `DDS` textures of a game install.

use pob_game_files::{Error, GameFiles};

use super::dds_image::decode_dds_image;
use crate::assets::dds::RgbaImage;

/// A file that names another file holds `*` and the path. Follow at most this many links.
const MAX_LINKS: usize = 4;

/// The result of reading a `DDS` texture from the game files.
pub(crate) enum Texture {
    /// The decoded `RGBA` image.
    Image(RgbaImage),
    /// The game files do not hold the texture path (or its link target).
    Missing,
    /// The bundle holding the texture (or its link target) is not downloaded on disk.
    NotDownloaded {
        /// The texture path whose read failed.
        path: String,
        /// The error message from `pob-game-files` naming the bundle.
        error: String,
    },
}

impl Texture {
    /// Returns the decoded image, or an error when the texture is missing or its bundle is not
    /// downloaded.
    pub(crate) fn require(self, dds_path: &str) -> Result<RgbaImage, String> {
        match self {
            Self::Image(image) => Ok(image),
            Self::Missing => Err(format!("the game files have no texture {dds_path}")),
            Self::NotDownloaded { path, error } => Err(format!("failed to read {path}: {error}")),
        }
    }
}

/// Reads and decodes the `DDS` texture at `dds_path`. A link file names the texture that it shows.
pub(crate) fn read_texture(files: &GameFiles, dds_path: &str) -> Result<Texture, String> {
    let mut path = dds_path.to_owned();
    for _ in 0..=MAX_LINKS {
        if !files.contains(&path) {
            return Ok(Texture::Missing);
        }
        let data = match files.read(&path) {
            Ok(data) => data,
            Err(err @ Error::UpdateNotFinished(_)) => {
                return Ok(Texture::NotDownloaded {
                    path,
                    error: err.to_string(),
                });
            }
            Err(err) => return Err(format!("failed to read {path}: {err}")),
        };
        match link_target(&data) {
            Some(target) => path = target,
            None => {
                return decode_dds_image(&data)
                    .map(Texture::Image)
                    .map_err(|err| format!("failed to decode {path}: {err}"));
            }
        }
    }
    Err(format!("{dds_path} links more than {MAX_LINKS} times"))
}

/// The path that a link file (`*` and the path, in `UTF-8` or `UTF-16LE`) names.
fn link_target(data: &[u8]) -> Option<String> {
    let rest = data.strip_prefix(b"*")?;
    let text = if rest.first() == Some(&0) {
        let units: Vec<u16> = rest[1..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|unit| u16::from_le_bytes(*unit))
            .collect();
        String::from_utf16(&units).ok()?
    } else {
        String::from_utf8(rest.to_vec()).ok()?
    };
    Some(text.trim_end_matches('\0').trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::link_target;

    #[test]
    fn link_files_name_their_target() {
        assert_eq!(
            link_target(b"*Art/2DItems/Rings/IronRing.dds").as_deref(),
            Some("Art/2DItems/Rings/IronRing.dds")
        );
        let utf16: Vec<u8> = "*Art/A.dds\0"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        assert_eq!(link_target(&utf16).as_deref(), Some("Art/A.dds"));
        assert_eq!(link_target(b"DDS "), None);
    }
}
