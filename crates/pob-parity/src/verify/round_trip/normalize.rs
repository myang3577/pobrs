//! Normal form of a build XML file. Two files with equal normal forms hold the same data.

use std::collections::BTreeMap;

use pob_core::Game;
use pob_core::build_xml::{CALCULATED_RESULTS, attribute_text};
use pob_core::tree_url::decode_tree_url;
use pob_data_gen::game_data::GameDataBundle;
use pob_poe2::item::with_current_base_names;
use roxmltree::Node;

use Rule::{Dropped, Flag, Number, Optional};

/// How the value of a modeled attribute changes on load.
#[derive(Clone, Copy)]
enum Rule {
    /// Only `true` is true. An absent attribute has the given value.
    Flag(bool),
    /// An absent, empty, or `nil` attribute has the given value.
    Optional(&'static str),
    /// A number that can have more than one spelling, such as `1` and `1.0`.
    Number,
    /// A load drops the value, and a save writes its own.
    Dropped,
}

/// The attributes that a save can write in another way, by element path below the root. All
/// other attributes must stay as they are.
const RULES: &[(&str, &[(&str, Rule)])] = &[
    (
        "Build",
        &[
            ("level", Optional("1")),
            ("mainSocketGroup", Optional("1")),
            ("characterLevelAutoMode", Flag(false)),
        ],
    ),
    (
        "Build/TimelessData",
        &[
            ("jewelTypeId", Number),
            ("conquerorTypeId", Number),
            ("devotionVariant1", Optional("1")),
            ("devotionVariant2", Optional("1")),
            ("jewelSocketId", Number),
            ("fallbackWeightModeIdx", Number),
            ("socketFilter", Flag(false)),
            ("socketAllocate", Flag(false)),
            // A load reads an absent distance as 0.
            ("socketFilterDistance", Optional("0")),
            ("searchList", Optional("")),
            ("searchListFallback", Optional("")),
        ],
    ),
    ("Tree", &[("activeSpec", Optional("1"))]),
    (
        "Tree/Spec",
        &[
            // A load converts a spec without the version to version 2.
            ("clusterHashFormatVersion", Optional("2")),
            ("secondaryAscendClassId", Optional("0")),
            ("nodes", Optional("")),
            ("masteryEffects", Optional("")),
        ],
    ),
    (
        "Tree/Spec/Overrides/AttributeOverride",
        &[
            ("strNodes", Optional("")),
            ("dexNodes", Optional("")),
            ("intNodes", Optional("")),
        ],
    ),
    (
        "Skills",
        &[
            ("activeSkillSet", Optional("1")),
            ("defaultGemLevel", Optional("normalMaximum")),
            ("defaultGemQuality", Optional("0")),
            ("sortGemsByDPS", Flag(true)),
            ("sortGemsByDPSField", Optional("CombinedDPS")),
            ("showSupportGemTypes", Optional("ALL")),
            ("showLegacyGems", Flag(false)),
        ],
    ),
    ("Skills/SkillSet", &[("id", Optional("1"))]),
    (
        "Skills/SkillSet/Skill",
        &[
            ("enabled", Flag(false)),
            ("includeInFullDPS", Flag(false)),
            ("mainActiveSkill", Optional("1")),
            ("mainActiveSkillCalcs", Optional("1")),
            ("groupCount", Optional("")),
            ("imbuedSupport", Optional("")),
            ("set1", Flag(true)),
            ("set2", Flag(true)),
        ],
    ),
    (
        "Skills/SkillSet/Skill/Gem",
        &[
            ("enabled", Flag(true)),
            ("enableGlobal1", Flag(true)),
            ("enableGlobal2", Flag(false)),
            ("corrupted", Flag(false)),
            ("corruptLevel", Optional("0")),
            ("count", Optional("1")),
            ("level", Optional("")),
            ("quality", Optional("")),
            ("skillPart", Optional("")),
            ("skillPartCalcs", Optional("")),
            ("skillMinion", Optional("")),
            ("skillMinionCalcs", Optional("")),
            ("skillMinionItemSet", Optional("")),
            ("skillMinionItemSetCalcs", Optional("")),
            ("skillMinionSkill", Optional("")),
            ("skillMinionSkillCalcs", Optional("")),
            ("skillMineCount", Optional("")),
            ("skillMineCountCalcs", Optional("")),
            ("skillStageCount", Optional("")),
            ("skillStageCountCalcs", Optional("")),
        ],
    ),
    (
        "Items",
        &[
            ("activeItemSet", Optional("1")),
            ("useSecondWeaponSet", Flag(false)),
            // pobrs always shows stat differences.
            ("showStatDifferences", Dropped),
        ],
    ),
    ("Items/Item/ModRange", &[("range", Number)]),
    (
        "Items/ItemSet",
        &[("id", Optional("1")), ("useSecondWeaponSet", Flag(false))],
    ),
    (
        "Items/ItemSet/Slot",
        &[("itemId", Optional("0")), ("active", Flag(false))],
    ),
    ("Config", &[("activeConfigSet", Optional("1"))]),
    ("Config/ConfigSet", &[("id", Optional("1"))]),
    ("Config/ConfigSet/Input", &[("number", Number)]),
    ("Config/ConfigSet/Placeholder", &[("number", Number)]),
    (
        "Config/ConfigSet/CustomModifierBlock",
        &[("enabled", Flag(true))],
    ),
    ("Calcs/Input", &[("number", Number)]),
    ("Calcs/Section", &[("collapsed", Flag(false))]),
    (
        "TreeView",
        &[
            ("zoomLevel", Number),
            ("zoomX", Number),
            ("zoomY", Number),
            ("searchStr", Optional("")),
            // pobrs always shows stat differences.
            ("showStatDifferences", Dropped),
        ],
    ),
    (
        "Party",
        &[
            ("destination", Optional("All")),
            ("append", Flag(false)),
            ("ShowAdvanceTools", Flag(false)),
        ],
    ),
];

/// Elements that a save can add or omit when they have no data.
const OPTIONAL_WHEN_EMPTY: &[&str] = &[
    "Build/TimelessData",
    "Tree",
    "Skills",
    "Items",
    "Config",
    "Notes",
    "Party",
    "Tree/Spec/Sockets",
    "Tree/Spec/Overrides",
    // Upstream `PassiveSpec:Save` writes one in each spec, also without attribute choices.
    "Tree/Spec/Overrides/AttributeOverride",
    "Tree/Spec/URL",
];

/// Elements that a save writes again from the current upstream lists, not from the file: the
/// sub-sections of the Calcs tab.
const REGENERATED: &[&str] = &["Calcs/Section"];

/// Elements that have a unique key and no order.
const KEYED: &[(&str, &str)] = &[
    ("Calcs/Input", "name"),
    ("Tree/Spec/Sockets/Socket", "nodeId"),
    ("Skills/SkillSet/Skill/Gem/StatSetIndex", "grantedEffect"),
    (
        "Skills/SkillSet/Skill/Gem/MinionSkillIndexLookup",
        "grantedEffect",
    ),
    (
        "Skills/SkillSet/Skill/Gem/MinionSkillIndexLookupCalcs",
        "grantedEffect",
    ),
];

/// Normal form of an element.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Normal {
    /// Attributes that do not have their default value.
    pub(super) attributes: BTreeMap<String, String>,
    pub(super) text: String,
    /// Child elements by name. Elements with the same name are in file order.
    pub(super) children: BTreeMap<String, Vec<Self>>,
}

/// Reads the normal form of `node`, the element at `path` below the root of a build of `game`.
pub(super) fn normalize(
    game: Game,
    data: Option<&GameDataBundle>,
    path: &str,
    node: Node<'_, '_>,
) -> Normal {
    let mut children: BTreeMap<String, Vec<Normal>> = BTreeMap::new();
    for child in node.children().filter(Node::is_element) {
        let name = child.tag_name().name();
        if CALCULATED_RESULTS.contains(&(node.tag_name().name(), name)) {
            continue;
        }
        let path = join(path, name);
        if REGENERATED.contains(&path.as_str()) {
            continue;
        }
        let normal = normalize(game, data, &path, child);
        if normal != Normal::default() || !OPTIONAL_WHEN_EMPTY.contains(&path.as_str()) {
            children.entry(name.to_owned()).or_default().push(normal);
        }
    }
    for (name, elements) in &mut children {
        let path = join(path, name);
        if let Some((_, key)) = KEYED.iter().find(|(keyed, _)| *keyed == path) {
            elements.sort_by(|a, b| a.attributes.get(*key).cmp(&b.attributes.get(*key)));
        }
    }
    let mut attributes: BTreeMap<String, String> = node
        .attributes()
        .filter_map(|attr| {
            let value = attribute(path, attr.name(), &attribute_text(node, attr))?;
            Some((attr.name().to_owned(), value))
        })
        .collect();
    if game == Game::Poe2 {
        normalize_poe2_attributes(path, node, &mut attributes);
    }
    Normal {
        attributes,
        text: text(game, data, path, node),
        children,
    }
}

/// Normalizes `PoE` 2 weapon-set attributes: `weaponSet` / legacy `useSecondWeaponSet` on `Items`
/// and `Items/ItemSet`, and `set3` (pre-set-3 default `set1 && set2`) on `Skills/SkillSet/Skill`.
fn normalize_poe2_attributes(
    path: &str,
    node: Node<'_, '_>,
    attributes: &mut BTreeMap<String, String>,
) {
    let raw = |name: &str| {
        node.attributes()
            .find(|attr| attr.name() == name)
            .map(|attr| attribute_text(node, attr))
    };
    match path {
        "Items" | "Items/ItemSet" => {
            attributes.remove("useSecondWeaponSet");
            attributes.remove("weaponSet");
            let weapon_set = raw("weaponSet")
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty() && value != "nil");
            let canonical = match weapon_set {
                Some(value) => value
                    .parse::<u32>()
                    .map_or(value, |set| set.clamp(1, 3).to_string()),
                None if raw("useSecondWeaponSet").as_deref() == Some("true") => "2".to_owned(),
                None => "1".to_owned(),
            };
            if canonical != "1" {
                attributes.insert("weaponSet".to_owned(), canonical);
            }
        }
        "Skills/SkillSet/Skill" => {
            let s1 = raw("set1").is_none_or(|value| value == "true");
            let s2 = raw("set2").is_none_or(|value| value == "true");
            let s3 = raw("set3").map_or(s1 && s2, |value| value == "true");
            if s3 {
                attributes.remove("set3");
            } else {
                attributes.insert("set3".to_owned(), "false".to_owned());
            }
        }
        _ => {}
    }
}

fn join(path: &str, name: &str) -> String {
    if path.is_empty() {
        name.to_owned()
    } else {
        format!("{path}/{name}")
    }
}

/// The normal form of an attribute value. `None` when it is the default.
fn attribute(path: &str, name: &str, value: &str) -> Option<String> {
    let rule = RULES
        .iter()
        .filter(|(element, _)| *element == path)
        .flat_map(|(_, attributes)| *attributes)
        .find(|(attribute, _)| *attribute == name)
        .map(|(_, rule)| *rule);
    match rule {
        Some(Flag(default)) => {
            let value = value == "true";
            (value != default).then(|| value.to_string())
        }
        Some(Optional(default)) => {
            let value = value.trim();
            (!value.is_empty() && value != "nil" && value != default).then(|| value.to_owned())
        }
        Some(Number) => Some(
            value
                .trim()
                .parse::<f64>()
                .map_or_else(|_| value.to_owned(), |number| number.to_string()),
        ),
        Some(Dropped) => None,
        None => Some(value.to_owned()),
    }
}

/// The normal form of the text of an element. Blank text is no text.
fn text(game: Game, data: Option<&GameDataBundle>, path: &str, node: Node<'_, '_>) -> String {
    let text: String = node
        .children()
        .filter(Node::is_text)
        .filter_map(|child| child.text())
        .collect();
    if text.trim().is_empty() {
        return String::new();
    }
    match path {
        "Items/Item" => {
            let trimmed = text.trim();
            // A load renames pre-1.0 PoE 2 base names to their 1.0 names, as upstream does.
            match (game, data) {
                (Game::Poe2, Some(data)) => {
                    with_current_base_names(trimmed, data).unwrap_or_else(|| trimmed.to_owned())
                }
                _ => trimmed.to_owned(),
            }
        }
        "Party/ImportedBuffs" => text.trim().to_owned(),
        "Tree/Spec/Overrides/Override" => {
            let lines: Vec<&str> = text
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .collect();
            lines.join("\n")
        }
        "Tree/Spec/URL" => url(game, text.trim()),
        _ => text,
    }
}

/// The class, nodes, and masteries of a passive tree URL, because their order is not data.
fn url(game: Game, url: &str) -> String {
    let Ok(mut decoded) = decode_tree_url(game, url) else {
        return url.to_owned();
    };
    decoded.nodes.sort_unstable();
    decoded.cluster_nodes.sort_unstable();
    decoded.mastery_effects.sort_unstable();
    format!("{decoded:?}")
}
