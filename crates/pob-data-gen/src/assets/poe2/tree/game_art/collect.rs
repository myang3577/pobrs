//! Collects all `PoE 2` passive tree sprite references from the local game files, matching
//! upstream `Export/Scripts/passivetree.lua`.

use std::collections::{BTreeMap, BTreeSet};

use super::tables::TreeArtTables;
use super::{TreeSheetKind, TreeSpriteEntry};
use crate::assets::game_files::{OpenInstall, UiImages, key, keys, text};
use crate::extract::tables::col_bool;

/// Hardcoded attribute option passives (`passivetree.lua:691-698`).
const BASE_ATTRIBUTES: &[u32] = &[26297, 14927, 57022, 46793, 44242, 5375];

/// Timeless jewel radius rings (`passivetree.lua:430-444`).
const ARTS_TO_LEGION: &[&str] = &[
    "Art/2DArt/UIImages/InGame/Abyss/AbyssPassiveSkillScreenJewelCircle1",
    "Art/2DArt/UIImages/InGame/PassiveSkillScreenEternalEmpireJewelCircle1",
    "Art/2DArt/UIImages/InGame/PassiveSkillScreenEternalEmpireJewelCircle2",
    "Art/2DArt/UIImages/InGame/PassiveSkillScreenKalguuranJewelCircle1",
    "Art/2DArt/UIImages/InGame/PassiveSkillScreenKalguuranJewelCircle2",
    "Art/2DArt/UIImages/InGame/PassiveSkillScreenKaruiJewelCircle1",
    "Art/2DArt/UIImages/InGame/PassiveSkillScreenKaruiJewelCircle2",
    "Art/2DArt/UIImages/InGame/PassiveSkillScreenMarakethJewelCircle1",
    "Art/2DArt/UIImages/InGame/PassiveSkillScreenMarakethJewelCircle2",
    "Art/2DArt/UIImages/InGame/PassiveSkillScreenTemplarJewelCircle1",
    "Art/2DArt/UIImages/InGame/PassiveSkillScreenTemplarJewelCircle2",
    "Art/2DArt/UIImages/InGame/PassiveSkillScreenVaalJewelCircle1",
    "Art/2DArt/UIImages/InGame/PassiveSkillScreenVaalJewelCircle2",
];

const BG_TREE_TEXTURE: &str =
    "art/textures/interface/2d/2dart/uiimages/ingame/passivetree/passivetreemaincirclebonuses.dds";
const BG_TREE_ACTIVE_TEXTURE: &str =
    "art/textures/interface/2d/2dart/uiimages/ingame/passivetree/passivetreemaincircleactive2.dds";
const ASCENDANCY_MIDDLE_UI: &str = "Art/2DArt/UIImages/InGame/PassiveSkillScreenAscendancyMiddle";
const START_NODE_INACTIVE_UI: &str =
    "Art/2DArt/UIImages/InGame/PassiveSkillScreenStartNodeBackgroundInactive";

/// Collected sprite entries grouped by sheet kind.
pub(super) type CollectedSprites = BTreeMap<TreeSheetKind, Vec<TreeSpriteEntry>>;

pub(super) struct Collector<'a> {
    pub(super) tables: &'a TreeArtTables,
    ui: &'a UiImages,
    seen: BTreeSet<(TreeSheetKind, String)>,
    sprites: CollectedSprites,
}

impl<'a> Collector<'a> {
    fn new(tables: &'a TreeArtTables, ui: &'a UiImages) -> Self {
        Self {
            tables,
            ui,
            seen: BTreeSet::new(),
            sprites: BTreeMap::new(),
        }
    }

    pub(super) fn push(
        &mut self,
        kind: TreeSheetKind,
        name: String,
        texture: String,
        rect: Option<[u32; 4]>,
    ) {
        if name.is_empty() || texture.is_empty() || !self.seen.insert((kind, name.clone())) {
            return;
        }
        let rect = rect.or_else(|| self.tables.ui_texture_rect(&texture));
        self.sprites.entry(kind).or_default().push(TreeSpriteEntry {
            name,
            texture,
            rect,
        });
    }

    pub(super) fn push_direct(&mut self, kind: TreeSheetKind, name: String, texture: String) {
        self.push(kind, name, texture, None);
    }

    pub(super) fn push_ui(
        &mut self,
        kind: TreeSheetKind,
        alias: Option<String>,
        ui_name: &str,
    ) -> Result<(), String> {
        let image = TreeArtTables::require_ui(self.ui, ui_name)?;
        let texture = image.texture.to_ascii_lowercase();
        let name = alias.unwrap_or_else(|| texture.clone());
        self.push(kind, name, texture, image.rect());
        Ok(())
    }

    pub(super) fn push_frame_art(
        &mut self,
        frame_key: usize,
        aliases: Option<[String; 3]>,
    ) -> Result<(), String> {
        let row = self
            .tables
            .frame_art
            .row(frame_key)
            .ok_or_else(|| format!("missing PassiveSkillTreeNodeFrameArt row {frame_key}"))?;
        let names = [
            text(row, "Normal")?,
            text(row, "CanAllocate")?,
            text(row, "Active")?,
        ];
        let aliases = match aliases {
            Some([normal, can_alloc, active]) => [Some(normal), Some(can_alloc), Some(active)],
            None => [None, None, None],
        };
        for (ui_name, alias) in names.into_iter().zip(aliases) {
            self.push_ui(TreeSheetKind::GroupBackground, alias, &ui_name)?;
        }
        Ok(())
    }

    fn collect_global_art(&mut self) -> Result<(), String> {
        let ui_art = self.tables.default_ui_art()?;
        for (col, aliases) in [
            (
                "GroupBackgroundSmall",
                ["PSGroupBackground1", "PSGroupBackgroundSmallBlank"],
            ),
            (
                "GroupBackgroundMedium",
                ["PSGroupBackground2", "PSGroupBackgroundMediumBlank"],
            ),
            (
                "GroupBackgroundLarge",
                ["PSGroupBackground3", "PSGroupBackgroundLargeBlank"],
            ),
        ] {
            let ui_name = text(ui_art, col)?;
            for alias in aliases {
                self.push_ui(
                    TreeSheetKind::GroupBackground,
                    Some(alias.to_owned()),
                    &ui_name,
                )?;
            }
        }
        for (col, aliases) in [
            (
                "PassiveFrame",
                [
                    "PSSkillFrame",
                    "PSSkillFrameHighlighted",
                    "PSSkillFrameActive",
                ],
            ),
            (
                "KeystoneFrame",
                [
                    "KeystoneFrameUnallocated",
                    "KeystoneFrameCanAllocate",
                    "KeystoneFrameAllocated",
                ],
            ),
            (
                "NotableFrame",
                [
                    "NotableFrameUnallocated",
                    "NotableFrameCanAllocate",
                    "NotableFrameAllocated",
                ],
            ),
            (
                "JewelFrame",
                [
                    "JewelFrameUnallocated",
                    "JewelFrameCanAllocate",
                    "JewelFrameAllocated",
                ],
            ),
        ] {
            let frame_key =
                key(ui_art, col)?.ok_or_else(|| format!("PassiveSkillTreeUIArt has no {col}"))?;
            self.push_frame_art(frame_key, Some(aliases.map(str::to_owned)))?;
        }
        self.push_ui(
            TreeSheetKind::GroupBackground,
            Some("AscendancyMiddle".to_owned()),
            ASCENDANCY_MIDDLE_UI,
        )?;
        self.push_ui(
            TreeSheetKind::GroupBackground,
            Some("PSStartNodeBackgroundInactive".to_owned()),
            START_NODE_INACTIVE_UI,
        )?;
        self.push_direct(
            TreeSheetKind::AscendancyBackground,
            "BGTree".to_owned(),
            BG_TREE_TEXTURE.to_owned(),
        );
        self.push_direct(
            TreeSheetKind::AscendancyBackground,
            "BGTreeActive".to_owned(),
            BG_TREE_ACTIVE_TEXTURE.to_owned(),
        );
        Ok(())
    }

    fn collect_jewel_and_legion(&mut self) -> Result<(), String> {
        for row in self.tables.jewel_art.rows() {
            let Some(item_row) = key(row, "Item")?.and_then(|k| self.tables.base_items.row(k))
            else {
                continue;
            };
            let name = text(item_row, "Name")?;
            if name.starts_with("[DNT") {
                continue;
            }
            self.push_ui(
                TreeSheetKind::JewelSockets,
                Some(name),
                &text(row, "JewelArt")?,
            )?;
        }
        for row in self.tables.unique_jewel_art.rows() {
            let Some(word_row) = key(row, "WordsKey")?.and_then(|k| self.tables.words.row(k))
            else {
                continue;
            };
            let name = text(word_row, "Text")?;
            if name.starts_with("[DNT") {
                continue;
            }
            self.push_ui(
                TreeSheetKind::JewelSockets,
                Some(name),
                &text(row, "JewelArt")?,
            )?;
        }
        for row in self.tables.alternate_passives.rows() {
            let icon = text(row, "DDSIcon")?;
            self.push_direct(TreeSheetKind::Legion, icon.clone(), icon);
        }
        for &ui_name in ARTS_TO_LEGION {
            self.push_ui(TreeSheetKind::Legion, None, ui_name)?;
        }
        Ok(())
    }

    /// Collects class and ascendancy backgrounds and per-ascendancy frames, returning a map of
    /// replaced ascendancy row index -> replacement ascendancy row index.
    fn collect_classes(&mut self) -> Result<BTreeMap<usize, usize>, String> {
        let mut replacements = BTreeMap::new();
        for &class_start_id in &self.tables.psg.roots {
            let Some(passive_row) = self.tables.passive_row(class_start_id) else {
                continue;
            };
            if text(passive_row, "Name")?.starts_with("[DNT") {
                continue;
            }
            for char_key in keys(passive_row, "ClassStart")? {
                self.collect_character_class(char_key, &mut replacements)?;
            }
        }
        Ok(replacements)
    }

    fn collect_character_class(
        &mut self,
        char_key: usize,
        replacements: &mut BTreeMap<usize, usize>,
    ) -> Result<(), String> {
        let Some(character) = self.tables.characters.row(char_key) else {
            return Ok(());
        };
        let char_name = text(character, "Name")?;
        if char_name.starts_with("[DNT") {
            return Ok(());
        }
        self.push_direct(
            TreeSheetKind::AscendancyBackground,
            format!("Classes{char_name}"),
            text(character, "PassiveTreeImage")?,
        );
        let Some(asc_indices) = self.tables.ascendancies_by_class.get(&char_key) else {
            return Ok(());
        };
        for &asc_idx in asc_indices {
            self.collect_ascendancy(asc_idx, replacements)?;
        }
        Ok(())
    }

    fn collect_ascendancy(
        &mut self,
        asc_idx: usize,
        replacements: &mut BTreeMap<usize, usize>,
    ) -> Result<(), String> {
        let Some(asc) = self.tables.ascendancy.row(asc_idx) else {
            return Ok(());
        };
        let asc_name = text(asc, "Name")?;
        if asc_name.starts_with("[DNT") || col_bool(asc, "isDisabled")? {
            return Ok(());
        }
        if let Some(replaced_key) = key(asc, "Replace")? {
            replacements.insert(replaced_key, asc_idx);
        }
        self.push_direct(
            TreeSheetKind::AscendancyBackground,
            format!("Classes{asc_name}"),
            text(asc, "PassiveTreeImage")?,
        );
        let ui_key =
            key(asc, "UIArt")?.ok_or_else(|| format!("Ascendancy '{asc_name}' has no UIArt"))?;
        let ui_row = self
            .tables
            .ui_art
            .row(ui_key)
            .ok_or_else(|| format!("missing PassiveSkillTreeUIArt row {ui_key}"))?;
        let passive_frame = key(ui_row, "PassiveFrame")?
            .ok_or_else(|| format!("Ascendancy '{asc_name}' UIArt has no PassiveFrame"))?;
        let notable_frame = key(ui_row, "NotableFrame")?
            .ok_or_else(|| format!("Ascendancy '{asc_name}' UIArt has no NotableFrame"))?;
        self.push_frame_art(
            passive_frame,
            Some([
                format!("{asc_name}FrameSmallNormal"),
                format!("{asc_name}FrameSmallCanAllocate"),
                format!("{asc_name}FrameSmallAllocated"),
            ]),
        )?;
        self.push_frame_art(
            notable_frame,
            Some([
                format!("{asc_name}FrameLargeNormal"),
                format!("{asc_name}FrameLargeCanAllocate"),
                format!("{asc_name}FrameLargeAllocated"),
            ]),
        )?;
        Ok(())
    }

    fn collect_base_attributes(&mut self) -> Result<(), String> {
        for &id in BASE_ATTRIBUTES {
            let Some(row) = self.tables.passive_row(id) else {
                continue;
            };
            if text(row, "Name")?.starts_with("[DNT") {
                continue;
            }
            let icon = text(row, "Icon")?;
            self.push_direct(TreeSheetKind::Skills, icon.clone(), icon);
        }
        Ok(())
    }
}

/// Collects every `PoE 2` passive tree sprite referenced by the installed game files.
pub(super) fn collect_tree_sprites(
    install: &OpenInstall,
    ui: &UiImages,
) -> Result<CollectedSprites, String> {
    let tables = TreeArtTables::load(install, ui)?;
    let mut collector = Collector::new(&tables, ui);
    collector.collect_global_art()?;
    collector.collect_jewel_and_legion()?;
    let replacements = collector.collect_classes()?;
    collector.collect_base_attributes()?;
    collector.collect_passives(&replacements)?;
    Ok(collector.sprites)
}
