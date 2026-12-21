//! The art that the `PoE 2` Atlas tree view draws, and where in the client each part comes from.

use std::collections::BTreeMap;

use pob_game_files::DatRow;

use crate::assets::game_files::{OpenInstall, key, read_table, text};
use crate::tree::AtlasTreeData;

/// The `PassiveSkillTrees` row of the Atlas tree.
const ATLAS_TREE_ID: &str = "Atlas";
/// The `PassiveSkillTreeNodeFrameArt` row of the start node of the main tree.
const MAIN_START_FRAME_ID: &str = "AtlasStart";
/// The frame states of a `PassiveSkillTreeNodeFrameArt` row.
const FRAME_STATES: [&str; 3] = ["Normal", "CanAllocate", "Active"];
/// The textures of a `PassiveSkillTreeConnectionArt` row.
const CONNECTION_FIELDS: [&str; 5] = [
    "Normal",
    "NormalActive",
    "Intermediate",
    "IntermediateActive",
    "Mask",
];

/// Where the pixels of a sprite come from.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Source {
    /// A UI image of `Art/UIImages1.txt`, by name.
    UiImage(String),
    /// A `DDS` texture, by path.
    Texture(String),
}

/// The art of the Atlas tree view, by manifest category and sprite name.
pub(super) struct AtlasArtSources {
    pub(super) sprites: BTreeMap<&'static str, BTreeMap<String, Source>>,
    /// The connection textures by image key (the connection art ID and the field, such as
    /// `AtlasNormal`).
    pub(super) connections: BTreeMap<String, String>,
    /// The ID of the connection art row, the prefix of the image keys.
    pub(super) connection_art: String,
}

/// The art of the nodes, frames, start nodes, backgrounds, connections, and Master keystones of
/// `atlas`.
pub(super) fn atlas_art_sources(
    install: &OpenInstall,
    atlas: &AtlasTreeData,
) -> Result<AtlasArtSources, String> {
    let mut sprites: BTreeMap<&'static str, BTreeMap<String, Source>> = BTreeMap::new();
    let skills = sprites.entry("skills").or_default();
    for node in &atlas.tree.nodes {
        let variant_icons = node.variants.iter().filter_map(|v| v.icon.as_ref());
        for icon in node.icon.iter().chain(variant_icons) {
            skills.insert(icon.clone(), Source::Texture(icon.clone()));
        }
    }
    let masters = sprites.entry("masterKeystones").or_default();
    for keystone in atlas.masters.iter().flat_map(|master| &master.keystones) {
        for icon in [&keystone.icon, &keystone.icon_active] {
            masters.insert(icon.clone(), Source::Texture(icon.clone()));
        }
    }

    let ui_art = atlas_ui_art(install)?;
    let ui_art = ui_art.row()?;
    let groups = sprites.entry("groupBackground").or_default();
    for column in [
        "GroupBackgroundSmall",
        "GroupBackgroundMedium",
        "GroupBackgroundLarge",
    ] {
        let image = text(ui_art, column)?;
        groups.insert(file_name(&image), Source::UiImage(image));
    }
    let frame_rows = read_table(install, "PassiveSkillTreeNodeFrameArt")?;
    let frames = sprites.entry("frame").or_default();
    for column in ["PassiveFrame", "NotableFrame", "KeystoneFrame"] {
        let row = linked_row(&frame_rows, key(ui_art, column)?, column)?;
        let id = text(row, "Id")?;
        for state in FRAME_STATES {
            frames.insert(format!("{id}{state}"), Source::UiImage(text(row, state)?));
        }
    }

    let mut starts = BTreeMap::new();
    let main_frame = frame_rows
        .rows()
        .find(|row| text(*row, "Id").is_ok_and(|id| id == MAIN_START_FRAME_ID))
        .ok_or("PassiveSkillTreeNodeFrameArt has no AtlasStart row")?;
    starts.insert(
        atlas.start_node.to_string(),
        Source::UiImage(text(main_frame, "Normal")?),
    );
    let mut backgrounds = BTreeMap::new();
    for row in read_table(install, "AtlasPassiveSkillSubTrees")?.rows() {
        let id = text(row, "Id")?;
        let subtree = atlas
            .subtrees
            .iter()
            .find(|subtree| subtree.id == id)
            .ok_or_else(|| format!("the atlas tree has no sub-tree {id}"))?;
        starts.insert(
            subtree.start_node.to_string(),
            Source::UiImage(text(row, "UI_Image")?),
        );
        let background = text(row, "UI_Background")?;
        backgrounds.insert(file_name(&background), Source::UiImage(background));
    }
    sprites.insert("startNode", starts);
    sprites.insert("subtreeBackground", backgrounds);

    let connection_rows = read_table(install, "PassiveSkillTreeConnectionArt")?;
    let connection_row = linked_row(
        &connection_rows,
        key(ui_art, "ConnectionsArt")?,
        "ConnectionsArt",
    )?;
    let connection_art = text(connection_row, "Id")?;
    let mut connections = BTreeMap::new();
    for field in CONNECTION_FIELDS {
        let texture = text(connection_row, field)?;
        if !texture.is_empty() {
            connections.insert(format!("{connection_art}{field}"), texture);
        }
    }
    Ok(AtlasArtSources {
        sprites,
        connections,
        connection_art,
    })
}

/// The `PassiveSkillTreeUIArt` table and the index of the row of the Atlas tree.
struct UiArtRow {
    table: pob_game_files::DatTable,
    index: usize,
}

impl UiArtRow {
    fn row(&self) -> Result<DatRow<'_>, String> {
        self.table
            .row(self.index)
            .ok_or_else(|| format!("PassiveSkillTreeUIArt has no row {}", self.index))
    }
}

fn atlas_ui_art(install: &OpenInstall) -> Result<UiArtRow, String> {
    let trees = read_table(install, "PassiveSkillTrees")?;
    let mut index = None;
    for row in trees.rows() {
        if text(row, "Id")? == ATLAS_TREE_ID {
            index = key(row, "UIArt")?;
        }
    }
    Ok(UiArtRow {
        table: read_table(install, "PassiveSkillTreeUIArt")?,
        index: index.ok_or("PassiveSkillTrees has no Atlas row with UI art")?,
    })
}

fn linked_row<'a>(
    table: &'a pob_game_files::DatTable,
    index: Option<usize>,
    column: &str,
) -> Result<DatRow<'a>, String> {
    index
        .and_then(|index| table.row(index))
        .ok_or_else(|| format!("the Atlas UI art has no {column} row"))
}

/// The last part of an art path: `BreachSubTreeBG` for
/// `Art/2DArt/UIImages/InGame/AtlasScreen/PrecursorTheme/BreachSubTreeBG`.
pub(super) fn file_name(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_owned()
}
