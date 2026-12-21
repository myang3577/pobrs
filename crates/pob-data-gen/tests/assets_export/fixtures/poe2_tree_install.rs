//! Minimal synthetic `PoE 2` passive tree tables, `.psg` graph, UI images, and `DDS` textures
//! for testing `PoE 2` target tree art export from a local game install.

use pob_game_files::testing::datc64;
use pob_game_files::{ColumnType, DatColumn, Value};

use super::game_install::{InstallFile, UiImage};
use super::poe2_install::solid_dds;

const QUEST_ICON_TEX: &str = "art/quest_icon.dds";
const BONUS_FRAME_TEX: &str = "art/bonus_frame.dds";
const GOLDEN_1_TEX: &str = "art/golden1.dds";
const ASC_FRAME_TEX: &str = "art/asc_frame.dds";
const STD_FRAME_TEX: &str = "art/std_frame.dds";
const GROUP_BG_TEX: &str = "art/group_bg.dds";
const EFFECT_TEX: &str = "art/effect.dds";
const JEWEL_TEX: &str = "art/jewel.dds";
const LEGION_RING_TEX: &str = "art/legion_ring.dds";
const BG_TREE_TEX: &str =
    "art/textures/interface/2d/2dart/uiimages/ingame/passivetree/passivetreemaincirclebonuses.dds";
const BG_TREE_ACTIVE_TEX: &str =
    "art/textures/interface/2d/2dart/uiimages/ingame/passivetree/passivetreemaincircleactive2.dds";

type TableSpec = (&'static str, Vec<DatColumn>, Vec<Vec<Value>>);
pub(crate) type SchemaTables = Vec<(&'static str, Vec<DatColumn>)>;

/// Color of the synthetic `PoE 2` tree skill and frame textures (`4x4` opaque gradient).
pub(crate) fn tree_gradient_dds() -> Vec<u8> {
    let pixels: Vec<u8> = (0..16u8)
        .flat_map(|idx| [idx * 16, 255 - idx * 8, 40 + idx, 255])
        .collect();
    crate::support::build_dx10_dds(4, 4, 1, 28, 1, &pixels)
}

fn col(name: &str, ty: ColumnType, list: bool) -> DatColumn {
    DatColumn {
        name: name.to_owned(),
        ty,
        list,
    }
}

fn scalar_cols(defs: &[(&str, ColumnType)]) -> Vec<DatColumn> {
    defs.iter()
        .map(|&(name, ty)| col(name, ty, false))
        .collect()
}

fn text(v: &str) -> Value {
    Value::String(v.to_owned())
}

fn key(idx: usize) -> Value {
    Value::Key(Some(idx))
}

fn no_key() -> Value {
    Value::Key(None)
}

/// Minimal version-3 `.psg` with root `1` and one group containing passives `1` (class start),
/// `2` (normal skill with recipe + mastery), `3` (quest reward with 1 variant), `4` (ascendancy).
fn build_synthetic_psg() -> Vec<u8> {
    let version = 3u16;
    let root_id = 1u64;
    let passives = [1u32, 2, 3, 4];
    let mut out = Vec::new();
    out.extend_from_slice(&version.to_le_bytes());
    out.extend_from_slice(&[0u8; 11]);
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&root_id.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&0.0f32.to_le_bytes());
    out.extend_from_slice(&0.0f32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.push(0);
    out.extend_from_slice(&u32::try_from(passives.len()).unwrap_or(0).to_le_bytes());
    for id in passives {
        out.extend_from_slice(&id.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
    }
    out
}

/// UI image entries needed by the synthetic `PoE 2` tree tables.
pub(crate) fn tree_ui_images() -> Vec<UiImage> {
    let mut out = vec![
        (
            "Art/UI/GroupBg".to_owned(),
            GROUP_BG_TEX.to_owned(),
            [0, 0, 3, 3],
        ),
        (
            "Art/UI/StdFrame".to_owned(),
            STD_FRAME_TEX.to_owned(),
            [0, 0, 3, 3],
        ),
        (
            "Art/UI/AscFrame".to_owned(),
            ASC_FRAME_TEX.to_owned(),
            [0, 0, 3, 3],
        ),
        (
            "Art/UI/BonusFrame".to_owned(),
            BONUS_FRAME_TEX.to_owned(),
            [0, 0, 3, 3],
        ),
        (
            "Art/UI/QuestIcon".to_owned(),
            QUEST_ICON_TEX.to_owned(),
            [0, 0, 3, 3],
        ),
        (
            "Art/UI/Effect".to_owned(),
            EFFECT_TEX.to_owned(),
            [0, 0, 3, 3],
        ),
        (
            "Art/UI/JewelRuby".to_owned(),
            JEWEL_TEX.to_owned(),
            [0, 0, 3, 3],
        ),
        (
            "Art/2DArt/UIImages/InGame/PassiveSkillScreenAscendancyMiddle".to_owned(),
            STD_FRAME_TEX.to_owned(),
            [0, 0, 3, 3],
        ),
        (
            "Art/2DArt/UIImages/InGame/PassiveSkillScreenStartNodeBackgroundInactive".to_owned(),
            GROUP_BG_TEX.to_owned(),
            [0, 0, 3, 3],
        ),
        (
            "Art/2DArt/UIImages/Common/GoldenNumber1".to_owned(),
            GOLDEN_1_TEX.to_owned(),
            [0, 0, 3, 3],
        ),
    ];
    for legion in [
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
    ] {
        out.push((legion.to_owned(), LEGION_RING_TEX.to_owned(), [0, 0, 3, 3]));
    }
    out
}

/// Synthetic `DDS` textures needed by the synthetic `PoE 2` tree tables.
pub(crate) fn tree_textures() -> Vec<(String, Vec<u8>)> {
    let grad = tree_gradient_dds();
    let solid = solid_dds(4, 4, [80, 120, 200, 255]);
    vec![
        ("Art/tree_skill.dds".to_owned(), grad.clone()),
        ("Art/tree_variant.dds".to_owned(), solid.clone()),
        ("Art/class_witch.dds".to_owned(), solid.clone()),
        ("Art/asc_lich.dds".to_owned(), solid.clone()),
        ("Art/oil_fear.dds".to_owned(), solid.clone()),
        ("Art/legion_icon.dds".to_owned(), solid.clone()),
        (BG_TREE_TEX.to_owned(), solid.clone()),
        (BG_TREE_ACTIVE_TEX.to_owned(), solid.clone()),
        (GROUP_BG_TEX.to_owned(), solid.clone()),
        (STD_FRAME_TEX.to_owned(), grad),
        (ASC_FRAME_TEX.to_owned(), solid.clone()),
        (BONUS_FRAME_TEX.to_owned(), solid.clone()),
        (QUEST_ICON_TEX.to_owned(), solid.clone()),
        (GOLDEN_1_TEX.to_owned(), solid.clone()),
        (EFFECT_TEX.to_owned(), solid.clone()),
        (JEWEL_TEX.to_owned(), solid.clone()),
        (LEGION_RING_TEX.to_owned(), solid),
    ]
}

fn core_ui_tables() -> Vec<TableSpec> {
    vec![
        (
            "PassiveSkillTrees",
            scalar_cols(&[
                ("Id", ColumnType::String),
                ("PassiveSkillGraph", ColumnType::String),
                ("UIArt", ColumnType::Key),
            ]),
            vec![vec![
                text("Default"),
                text("Metadata/PassiveSkillGraph"),
                key(0),
            ]],
        ),
        (
            "PassiveSkillTreeUIArt",
            scalar_cols(&[
                ("GroupBackgroundSmall", ColumnType::String),
                ("GroupBackgroundMedium", ColumnType::String),
                ("GroupBackgroundLarge", ColumnType::String),
                ("PassiveFrame", ColumnType::Key),
                ("NotableFrame", ColumnType::Key),
                ("KeystoneFrame", ColumnType::Key),
                ("JewelFrame", ColumnType::Key),
            ]),
            vec![
                vec![
                    text("Art/UI/GroupBg"),
                    text("Art/UI/GroupBg"),
                    text("Art/UI/GroupBg"),
                    key(0),
                    key(0),
                    key(0),
                    key(0),
                ],
                vec![
                    text("Art/UI/GroupBg"),
                    text("Art/UI/GroupBg"),
                    text("Art/UI/GroupBg"),
                    key(1),
                    key(1),
                    key(1),
                    no_key(),
                ],
            ],
        ),
        (
            "PassiveSkillTreeNodeFrameArt",
            scalar_cols(&[
                ("Id", ColumnType::String),
                ("Normal", ColumnType::String),
                ("CanAllocate", ColumnType::String),
                ("Active", ColumnType::String),
            ]),
            vec![
                vec![
                    text("Standard"),
                    text("Art/UI/StdFrame"),
                    text("Art/UI/StdFrame"),
                    text("Art/UI/StdFrame"),
                ],
                vec![
                    text("Ascend"),
                    text("Art/UI/AscFrame"),
                    text("Art/UI/AscFrame"),
                    text("Art/UI/AscFrame"),
                ],
                vec![
                    text("BonusMultiChoice"),
                    text("Art/UI/BonusFrame"),
                    text("Art/UI/BonusFrame"),
                    text("Art/UI/BonusFrame"),
                ],
            ],
        ),
    ]
}

fn passive_row(
    id: u32,
    name: &str,
    icon: &str,
    asc: Value,
    mastery: Value,
    variant: Value,
    class_start: Vec<Value>,
) -> Vec<Value> {
    vec![
        Value::UInt(id),
        text(name),
        text(icon),
        Value::Bool(false),
        Value::Bool(false),
        asc,
        no_key(),
        mastery,
        Value::Bool(false),
        variant,
        Value::List(class_start),
    ]
}

fn class_tables() -> Vec<TableSpec> {
    vec![
        (
            "Characters",
            scalar_cols(&[
                ("Name", ColumnType::String),
                ("PassiveTreeImage", ColumnType::String),
            ]),
            vec![vec![text("Witch"), text("Art/class_witch.dds")]],
        ),
        (
            "Ascendancy",
            scalar_cols(&[
                ("Class", ColumnType::Key),
                ("Name", ColumnType::String),
                ("PassiveTreeImage", ColumnType::String),
                ("isDisabled", ColumnType::Bool),
                ("Replace", ColumnType::Key),
                ("UIArt", ColumnType::Key),
            ]),
            vec![vec![
                key(0),
                text("Lich"),
                text("Art/asc_lich.dds"),
                Value::Bool(false),
                no_key(),
                key(1),
            ]],
        ),
    ]
}

fn passive_tables() -> Vec<TableSpec> {
    let mut passive_cols = scalar_cols(&[
        ("PassiveSkillNodeId", ColumnType::UInt),
        ("Name", ColumnType::String),
        ("Icon", ColumnType::String),
        ("IsOnlyImage", ColumnType::Bool),
        ("JewelSocket", ColumnType::Bool),
        ("Ascendancy", ColumnType::Key),
        ("FrameArt", ColumnType::Key),
        ("MasteryGroup", ColumnType::Key),
        ("Attribute", ColumnType::Bool),
        ("VariantType", ColumnType::Key),
    ]);
    passive_cols.push(col("ClassStart", ColumnType::Key, true));

    vec![
        (
            "PassiveSkills",
            passive_cols,
            vec![
                passive_row(
                    1,
                    "WITCH",
                    "Art/tree_skill.dds",
                    no_key(),
                    no_key(),
                    no_key(),
                    vec![key(0)],
                ),
                passive_row(
                    2,
                    "Spell Damage",
                    "Art/tree_skill.dds",
                    no_key(),
                    key(0),
                    no_key(),
                    Vec::new(),
                ),
                passive_row(
                    3,
                    "Quest Choice",
                    "",
                    no_key(),
                    no_key(),
                    key(0),
                    Vec::new(),
                ),
                passive_row(
                    4,
                    "Lich Node",
                    "Art/tree_skill.dds",
                    key(0),
                    no_key(),
                    no_key(),
                    Vec::new(),
                ),
                passive_row(
                    5,
                    "Quest Option 1",
                    "Art/tree_variant.dds",
                    no_key(),
                    no_key(),
                    no_key(),
                    Vec::new(),
                ),
            ],
        ),
        (
            "PassiveSkillQuestStaticRewards",
            scalar_cols(&[
                ("PassiveSkill", ColumnType::Key),
                ("Icon", ColumnType::String),
            ]),
            vec![vec![key(2), text("Art/UI/QuestIcon")]],
        ),
        (
            "PassiveSkillVariants",
            scalar_cols(&[("Type", ColumnType::Key), ("Variant", ColumnType::Key)]),
            vec![vec![key(0), key(4)]],
        ),
        (
            "ClassPassiveSkillOverrides",
            scalar_cols(&[
                ("OriginalNode", ColumnType::Key),
                ("SwitchedNode", ColumnType::Key),
            ]),
            vec![],
        ),
        (
            "AscendancyPassiveSkillOverrides",
            scalar_cols(&[
                ("OriginalNode", ColumnType::Key),
                ("SwitchedNode", ColumnType::Key),
            ]),
            vec![],
        ),
    ]
}

fn extra_art_tables() -> Vec<TableSpec> {
    vec![
        (
            "BlightCraftingResults",
            scalar_cols(&[("PassiveSkillsKey", ColumnType::Key)]),
            vec![vec![key(1)]],
        ),
        (
            "BlightCraftingRecipes",
            vec![
                col("BlightCraftingResultsKey", ColumnType::Key, false),
                col("Recipe", ColumnType::Key, true),
            ],
            vec![vec![key(0), Value::List(vec![key(0)])]],
        ),
        (
            "BlightCraftingItems",
            scalar_cols(&[("NameShort", ColumnType::String), ("Oil", ColumnType::Key)]),
            vec![vec![text("Fear"), key(0)]],
        ),
        (
            "PassiveSkillMasteryGroups",
            scalar_cols(&[("MasteryArt", ColumnType::Key)]),
            vec![vec![key(0)]],
        ),
        (
            "PassiveSkillTreeMasteryArt",
            scalar_cols(&[("Effect", ColumnType::String)]),
            vec![vec![text("Art/UI/Effect")]],
        ),
        (
            "BaseItemTypes",
            scalar_cols(&[
                ("Name", ColumnType::String),
                ("ItemVisualIdentityKey", ColumnType::Key),
            ]),
            vec![vec![text("Ruby"), key(0)]],
        ),
        (
            "ItemVisualIdentity",
            scalar_cols(&[("DDSFile", ColumnType::String)]),
            vec![vec![text("Art/oil_fear.dds")]],
        ),
        (
            "PassiveJewelArt",
            scalar_cols(&[("Item", ColumnType::Key), ("JewelArt", ColumnType::String)]),
            vec![vec![key(0), text("Art/UI/JewelRuby")]],
        ),
        (
            "PassiveJewelUniqueArt",
            scalar_cols(&[
                ("WordsKey", ColumnType::Key),
                ("JewelArt", ColumnType::String),
            ]),
            vec![],
        ),
        (
            "Words",
            scalar_cols(&[("Text", ColumnType::String)]),
            vec![],
        ),
        (
            "AlternatePassiveSkills",
            scalar_cols(&[("DDSIcon", ColumnType::String)]),
            vec![vec![text("Art/legion_icon.dds")]],
        ),
    ]
}

/// Returns the `(table_name, columns)` schema definitions and encoded `.datc64` + `.psg` files
/// for a minimal `PoE 2` passive tree install.
pub(crate) fn tree_schema_and_files() -> Result<(SchemaTables, Vec<InstallFile>), String> {
    let mut tables_spec = core_ui_tables();
    tables_spec.extend(class_tables());
    tables_spec.extend(passive_tables());
    tables_spec.extend(extra_art_tables());

    let mut schema_tables = Vec::with_capacity(tables_spec.len());
    let mut files = Vec::with_capacity(tables_spec.len() + 1);
    for (name, columns, rows) in tables_spec {
        let bytes = datc64(&columns, &rows)?;
        files.push((format!("Data/Balance/{name}.datc64"), bytes));
        schema_tables.push((name, columns));
    }
    files.push((
        "Metadata/PassiveSkillGraph.psg".to_owned(),
        build_synthetic_psg(),
    ));
    Ok((schema_tables, files))
}
