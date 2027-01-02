//! Writes the pictures of the entries that are not base items or have a better picture.

use std::collections::BTreeMap;
use std::path::Path;

use pob_core::Game;

use super::Entries;
use crate::assets::export::export_staged;
use crate::assets::game_files::{OpenInstall, Texture, UiImage, UiImages, read_texture};
use crate::assets::parallel::par_try_map;
use crate::assets::poe2::tree::write_lossy_webp;
use crate::reference::{REFERENCE_ART_DIR, ReferenceArt};

/// The folders of the game that the path of a picture does not repeat.
const ART_ROOTS: &[&str] = &[
    "Art/2DItems/",
    "Art/2DArt/UIImages/InGame/",
    "Art/2DArt/",
    "Art/",
];

/// The path of the file of the game picture `name` inside the folder of the pictures.
pub(super) fn art_file(name: &str) -> String {
    let rest = ART_ROOTS.iter().find_map(|root| name.strip_prefix(root));
    let stem = rest.unwrap_or(name).trim_end_matches(".dds");
    format!("{stem}.webp")
}

/// A picture to write.
struct Picture {
    file: String,
    /// The part of the texture that shows it. `None` for the whole texture.
    part: Option<UiImage>,
}

/// Writes the pictures that the entries name into `assets_dir`, the `assets/<game>` folder, and
/// puts the files into the entries. The name of a picture is a `.dds` texture or an image of the
/// interface. An entry whose picture the game does not have gets none. Returns the names of these.
pub(super) fn write(
    install: &OpenInstall,
    entries: &mut Entries,
    assets_dir: &Path,
) -> Result<Vec<String>, String> {
    let named = entries
        .values()
        .flatten()
        .filter_map(|entry| entry.art.as_ref());
    let pictures = named.filter_map(|art| match art {
        ReferenceArt::File(name) => Some(name.clone()),
        ReferenceArt::Item(_) => None,
    });
    let (textures, mut missing) = textures(install, pictures)?;
    let out_dir = assets_dir.join(REFERENCE_ART_DIR);
    let unread = export_staged(&out_dir, install.game, |staging| {
        par_try_map(&textures, |_, (texture, pictures)| {
            let image = match read_texture(&install.files, texture)? {
                Texture::Image(image) => image,
                Texture::Missing => return Ok(Some(texture.clone())),
                Texture::NotDownloaded { path, error } => return Err(format!("{path}: {error}")),
            };
            for picture in pictures {
                let path = staging.join(&picture.file);
                match &picture.part {
                    Some(part) => write_lossy_webp(&path, &part.crop(&image)?)?,
                    None => write_lossy_webp(&path, &image)?,
                }
            }
            Ok(None)
        })
    })?;
    missing.extend(unread.into_iter().flatten());
    for entry in entries.values_mut().flatten() {
        if let Some(ReferenceArt::File(name)) = &entry.art {
            let file = format!("{REFERENCE_ART_DIR}/{}", art_file(name));
            let is_written = assets_dir.join(&file).is_file();
            entry.art = is_written.then_some(ReferenceArt::File(file));
        }
    }
    Ok(missing)
}

/// Whether `name` is a texture and not an image of the interface.
fn is_texture(name: &str) -> bool {
    Path::new(name)
        .extension()
        .is_some_and(|extension| extension == "dds")
}

/// The pictures of each texture, and the names that the game does not know.
type Textures = (Vec<(String, Vec<Picture>)>, Vec<String>);

fn textures(
    install: &OpenInstall,
    names: impl Iterator<Item = String>,
) -> Result<Textures, String> {
    let mut lists = vec![UiImages::read(&install.files)?];
    if install.game == Game::Poe1 {
        lists.push(UiImages::read_cards(&install.files)?);
    }
    let mut names: Vec<_> = names.collect();
    names.sort();
    names.dedup();
    let mut textures: BTreeMap<String, Vec<Picture>> = BTreeMap::new();
    let mut missing = Vec::new();
    for name in names {
        let file = art_file(&name);
        let part = lists.iter().find_map(|list| list.get(&name)).cloned();
        let texture = match &part {
            Some(part) => part.texture.clone(),
            None if is_texture(&name) => name,
            None => {
                missing.push(name);
                continue;
            }
        };
        let picture = Picture { file, part };
        textures.entry(texture).or_default().push(picture);
    }
    Ok((textures.into_iter().collect(), missing))
}
