//! Game-file tables and lookup indexes for `PoE 2` passive tree art extraction.

use std::collections::HashMap;
use std::ops::Deref;

use pob_game_files::{DatRow, DatTable, PassiveGraph};

use crate::assets::game_files::{OpenInstall, UiImage, UiImages, key, read_table, text};
use crate::tree::export::poe2::core_tables::Poe2TreeCoreTables;

/// Loaded tables and indexes for collecting `PoE 2` passive tree art sprites.
pub(super) struct TreeArtTables {
    core: Poe2TreeCoreTables,
    pub(super) psg: PassiveGraph,
    pub(super) item_visuals: DatTable,
    pub(super) jewel_art: DatTable,
    pub(super) unique_jewel_art: DatTable,
    pub(super) words: DatTable,
    pub(super) alternate_passives: DatTable,
    texture_rects: HashMap<String, [u32; 4]>,
}

impl Deref for TreeArtTables {
    type Target = Poe2TreeCoreTables;

    fn deref(&self) -> &Self::Target {
        &self.core
    }
}

impl TreeArtTables {
    pub(super) fn load(install: &OpenInstall, ui: &UiImages) -> Result<Self, String> {
        let core = Poe2TreeCoreTables::load(&install.files, &install.schema)?;
        let psg_path = core.default_psg_path()?;
        let psg_bytes = install
            .files
            .read(&psg_path)
            .map_err(|err| format!("failed to read {psg_path}: {err}"))?;
        let psg = PassiveGraph::parse(&psg_bytes)
            .map_err(|err| format!("failed to parse {psg_path}: {err}"))?;

        Ok(Self {
            core,
            psg,
            item_visuals: read_table(install, "ItemVisualIdentity")?,
            jewel_art: read_table(install, "PassiveJewelArt")?,
            unique_jewel_art: read_table(install, "PassiveJewelUniqueArt")?,
            words: read_table(install, "Words")?,
            alternate_passives: read_table(install, "AlternatePassiveSkills")?,
            texture_rects: ui.texture_rects(),
        })
    }

    pub(super) fn default_ui_art(&self) -> Result<DatRow<'_>, String> {
        for row in self.passive_skill_trees.rows() {
            if text(row, "Id")? == "Default" {
                let ui_key = key(row, "UIArt")?
                    .ok_or_else(|| "PassiveSkillTrees 'Default' row has no UIArt".to_owned())?;
                return self
                    .ui_art
                    .row(ui_key)
                    .ok_or_else(|| format!("missing PassiveSkillTreeUIArt row {ui_key}"));
            }
        }
        Err("PassiveSkillTrees has no 'Default' row".to_owned())
    }

    pub(super) fn require_ui<'a>(ui: &'a UiImages, name: &str) -> Result<&'a UiImage, String> {
        ui.get(name)
            .ok_or_else(|| format!("Art/UIImages1.txt has no image '{name}'"))
    }

    pub(super) fn ui_texture_rect(&self, texture: &str) -> Option<[u32; 4]> {
        self.texture_rects
            .get(&texture.to_ascii_lowercase())
            .copied()
    }
}
