//! Reads the `DDS` textures of a game install.

use pob_game_files::GameFiles;

use super::dds_image::decode_dds_image;
use crate::assets::dds::RgbaImage;

/// A file that names another file holds `*` and the path. Follow at most this many links.
const MAX_LINKS: usize = 4;

/// Reads and decodes the `DDS` texture at `dds_path`, or `None` if the game files do not hold it.
/// A link file names the texture that it shows.
pub(crate) fn read_texture(files: &GameFiles, dds_path: &str) -> Result<Option<RgbaImage>, String> {
    let mut path = dds_path.to_owned();
    for _ in 0..=MAX_LINKS {
        if !files.contains(&path) {
            return Ok(None);
        }
        let data = files
            .read(&path)
            .map_err(|err| format!("failed to read {path}: {err}"))?;
        match link_target(&data) {
            Some(target) => path = target,
            None => {
                return decode_dds_image(&data)
                    .map(Some)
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
