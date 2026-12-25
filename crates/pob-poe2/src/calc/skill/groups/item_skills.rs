//! The skills that items grant (`Item.lua:2984-3003`, `CalcSetup.lua:1274-1284`).

use pob_core::build_xml::{BuildDocument, RawItem};
use pob_data_gen::game_data::{CharacterSkillDisplayMod, GameDataBundle, SkillDef, SkillOrigin};

use crate::calc::items::{find_base, valid_slot, weapon_slot_set};
use crate::calc::setup::active_item_set;
use crate::calc::setup::weapon_sets::DEFAULT_ATTACK_SOURCE;
use crate::item::{Item, LineFlag, ModLine, Rarity};
use crate::mod_parser::ModParser;

use super::equipment_grants::EquipmentGrants;

/// Slots in the order in which upstream reads the skills of their items.
const SLOTS: [&str; 25] = [
    "Weapon 1",
    "Weapon 1 Swap",
    "Weapon 1 Set 3",
    "Weapon 2",
    "Weapon 2 Swap",
    "Weapon 2 Set 3",
    "Helmet",
    "Body Armour",
    "Gloves",
    "Boots",
    "Amulet",
    "Ring 1",
    "Ring 2",
    "Ring 3",
    "Belt",
    "Charm 1",
    "Charm 2",
    "Charm 3",
    "Charm 4",
    "Charm 5",
    "Charm 6",
    "Flask 1",
    "Flask 2",
    "Prospero's Coin 1",
    "Prospero's Coin 2",
];

/// Weapon slots of each weapon set.
pub(super) const WEAPON_SLOTS: [[&str; 2]; 3] = [
    ["Weapon 1", "Weapon 2"],
    ["Weapon 1 Swap", "Weapon 2 Swap"],
    ["Weapon 1 Set 3", "Weapon 2 Set 3"],
];

/// A skill that an item grants.
pub(super) struct ItemSkill<'a> {
    pub skill: &'a SkillDef,
    pub level: u32,
    /// Source of the socket group of the skill, `Item:<id>:<item name>` for an item.
    pub source: String,
    pub slot: &'a str,
    /// Whether supports can support the skill.
    pub supports: bool,
    /// The item and slot of the grant in upstream saves before equipment skill variants.
    pub legacy: Option<LegacyGrant<'a>>,
}

pub(super) struct LegacyGrant<'a> {
    pub source: String,
    pub slot: &'a str,
    pub skill_id: &'a str,
}

impl ItemSkill<'_> {
    /// Whether the skill is the default attack of a weapon, which every build with the weapon has.
    pub(super) fn is_default_attack(&self) -> bool {
        self.source == DEFAULT_ATTACK_SOURCE
    }
}

/// What a modifier line says about a granted skill.
#[derive(Debug, PartialEq, Eq)]
enum SkillLine {
    Grants {
        name: String,
        level: u32,
        supports: bool,
    },
    /// The item has a skill that no gem grants.
    Bloodbarrier,
    /// The item grants its own triggered version of the skill.
    Triggers(String),
}

fn skill_line(line: &str) -> Option<SkillLine> {
    let text = line.trim().to_lowercase();
    let grants = |name: &str, level, supports| SkillLine::Grants {
        name: name.replace(" skill", ""),
        level,
        supports,
    };
    if let Some(rest) = text.strip_prefix("grants skill: ") {
        return match rest.strip_prefix("level ") {
            Some(rest) => {
                let (level, name) = rest.split_once(' ')?;
                Some(grants(name, level.parse().ok()?, true))
            }
            None => Some(grants(rest, 1, true)),
        };
    }
    if let Some((name, event)) = text
        .strip_prefix("curse enemies with ")
        .and_then(|rest| rest.split_once(" on "))
    {
        return (!event.contains(' ')).then(|| grants(name, 1, false));
    }
    if text.starts_with("inflict corrupted blood for ") && text.contains(" on block, dealing ") {
        return Some(SkillLine::Bloodbarrier);
    }
    let (name, _) = text.strip_prefix("trigger ").and_then(|rest| {
        rest.split_once(" skill on ")
            .or_else(|| rest.split_once(" every "))
    })?;
    Some(SkillLine::Triggers(name.to_owned()))
}

fn is_triggered_version(skill: &SkillDef) -> bool {
    !skill.is_support && skill.skill_types.iter().any(|t| t == "InbuiltTrigger")
}

/// The skills of the gems with the name `name`, which is in lower case.
fn skills_named<'a>(
    data: &'a GameDataBundle,
    name: &str,
) -> impl DoubleEndedIterator<Item = &'a SkillDef> {
    data.gems.iter().filter_map(move |gem| {
        data.skill_for_gem(gem).filter(|skill| {
            gem.name.eq_ignore_ascii_case(name) || skill.name.eq_ignore_ascii_case(name)
        })
    })
}

/// The unambiguous non-support item skill named `name` (`itemSkillByName`, `ModParser.lua`).
fn unique_item_skill_named<'a>(data: &'a GameDataBundle, name: &str) -> Option<&'a SkillDef> {
    let mut matches = data.skills.iter().filter(|skill| {
        skill.origin == SkillOrigin::Item && !skill.is_support && skill.name == name
    });
    let first = matches.next()?;
    matches.next().is_none().then_some(first)
}

/// The skill that `Grants Skill: <name>` grants (`gemIdLookup` and `grantedExtraSkill`,
/// `ModParser.lua`). A support and a triggered version do not replace an active skill of the same
/// name; when only a support matches, its unambiguous item-granted effect is used.
pub(in crate::calc) fn skill_named<'a>(
    data: &'a GameDataBundle,
    name: &str,
) -> Option<&'a SkillDef> {
    let skill = skills_named(data, name)
        .rfind(|skill| !skill.is_support && !is_triggered_version(skill))
        .or_else(|| skills_named(data, name).next())?;
    if !skill.is_support {
        return Some(skill);
    }
    let gem = data
        .gems
        .iter()
        .find(|gem| gem.granted_effect_id == skill.id)?;
    let target = gem.secondary_effect_name.as_deref().unwrap_or(&gem.name);
    unique_item_skill_named(data, target)
}

/// The skills that the lines of `item` grant, each with its level and whether supports can
/// support it.
fn skills_of_lines<'a>(
    lines: &[String],
    data: &'a GameDataBundle,
    resolve: impl Fn(&str) -> Option<&'a SkillDef>,
) -> Vec<(&'a SkillDef, u32, bool, &'a SkillDef)> {
    let parsed: Vec<SkillLine> = lines.iter().filter_map(|line| skill_line(line)).collect();
    let version = |granted: &str| {
        let triggers = |line: &SkillLine| *line == SkillLine::Triggers(granted.to_owned());
        parsed
            .iter()
            .any(triggers)
            .then(|| skills_named(data, granted).find(|skill| is_triggered_version(skill)))
            .flatten()
    };
    parsed
        .iter()
        .filter_map(|line| match line {
            SkillLine::Grants {
                name,
                level,
                supports,
            } => {
                let skill = version(name).or_else(|| skill_named(data, name))?;
                let resolved = resolve(name).unwrap_or(skill);
                Some((resolved, *level, *supports, skill))
            }
            SkillLine::Bloodbarrier => {
                let skill = data.skill_by_id("BloodbarrierPlayer")?;
                Some((skill, 1, false, skill))
            }
            SkillLine::Triggers(_) => None,
        })
        .collect()
}

/// Source of the socket group of a skill of `item` (`modSource`, `Item.lua:1427-1429`).
pub(super) fn item_source(item: &RawItem, parser: &ModParser) -> String {
    let parsed = Item::from_raw_item(item, None, parser);
    let without_variant = |name: &str| match name.split_once(" (") {
        Some((name, rest)) if rest.ends_with(')') => name.to_owned(),
        _ => name.to_owned(),
    };
    let name = match parsed.base_name.as_deref() {
        Some(base) if matches!(parsed.rarity, Rarity::Rare | Rarity::Unique | Rarity::Relic) => {
            format!("{}, {}", parsed.name, without_variant(base))
        }
        _ => parsed.name,
    };
    format!("Item:{}:{name}", item.id)
}

/// The part of a group source that names the item: `Item:<id>:` for an item. Upstream names the
/// item too, which the build file of another version can spell in another way.
pub(super) fn source_key(source: &str) -> &str {
    source
        .strip_prefix("Item:")
        .and_then(|rest| rest.find(':'))
        .map_or(source, |end| &source[..end + "Item::".len()])
}

fn can_grant_skills(item: &RawItem) -> bool {
    let starts = |text: &[u8]| {
        [
            "grants skill: ",
            "curse enemies with ",
            "inflict corrupted blood for ",
        ]
        .iter()
        .any(|start| {
            text.get(..start.len())
                .is_some_and(|text| text.eq_ignore_ascii_case(start.as_bytes()))
        })
    };
    let text = item.text.as_bytes();
    (0..text.len()).any(|index| {
        matches!(text[index], b'g' | b'G' | b'c' | b'C' | b'i' | b'I') && starts(&text[index..])
    })
}

/// The items of the active item set.
pub(super) struct SlotItems<'a, 'f> {
    pub doc: &'a BuildDocument,
    pub data: &'a GameDataBundle,
    pub parser: &'a ModParser,
    /// Number of weapon sets available (`Poe2CharacterConstants::weapon_set_count`).
    pub weapon_set_count: u32,
    /// Whether the passives set a flag.
    pub has_flag: &'f dyn Fn(&str) -> bool,
}

impl<'a> SlotItems<'a, '_> {
    /// The item in `slot`, also when it does not count.
    pub(super) fn equipped(&self, slot: &str) -> Option<&'a RawItem> {
        let set = active_item_set(self.doc)?;
        let entry = set.slots.iter().find(|entry| entry.name == slot)?;
        self.doc.items.iter().find(|item| item.id == entry.item_id)
    }

    /// Whether the item in `slot` counts.
    pub(super) fn is_valid(&self, slot: &str) -> bool {
        if weapon_slot_set(slot).is_some_and(|set| set > self.weapon_set_count) {
            return false;
        }
        active_item_set(self.doc).is_some_and(|set| {
            let entry = set.slots.iter().find(|entry| entry.name == slot);
            entry.is_some_and(|entry| {
                valid_slot(
                    self.doc,
                    set,
                    entry,
                    (self.data, self.parser),
                    self.has_flag,
                )
            })
        })
    }

    /// The skills that the items of available weapon sets grant. An item that another item turns
    /// off grants its skills, as upstream.
    pub(super) fn granted_skills(&self) -> Vec<ItemSkill<'a>> {
        let mut skills = Vec::new();
        for slot in SLOTS {
            let Some(item) = self
                .equipped(slot)
                .filter(|item| can_grant_skills(item) && self.is_valid(slot))
            else {
                continue;
            };
            let parsed = Item::from_raw_item(item, Some(self.data), self.parser);
            let base = find_base(self.data, &parsed);
            let equipment = EquipmentGrants::new(self.data, base, &parsed);
            skills.extend(item_grants(
                (self.data, self.parser),
                item,
                slot,
                &parsed,
                &equipment,
            ));
        }
        skills
    }
}

fn byrnabas_immunity_element(item: &Item, parser: &ModParser) -> Option<&'static str> {
    let mut cold = false;
    let mut lightning = false;
    for line in item
        .active_lines()
        .into_iter()
        .filter(|line| !line.has(LineFlag::Disabled))
    {
        for modifier in &parser.parse_shared(&line.text()).mods {
            cold |= modifier.name == "ChillImmune";
            lightning |= modifier.name == "ShockImmune";
        }
    }
    match (cold, lightning) {
        (true, false) => Some("Cold"),
        (false, true) => Some("Lightning"),
        _ => None,
    }
}

/// Storm Caster has two granted effects with the same display name (`Item.lua:3097-3106`).
/// Resolves the Cold or Lightning variant from Byrnabas's variant group or paired immunity.
pub(in crate::calc) fn resolve_byrnabas_storm_caster<'a>(
    item: &Item,
    skill: &'a SkillDef,
    data: &'a GameDataBundle,
    parser: &ModParser,
) -> &'a SkillDef {
    if item.name != "Byrnabas"
        || !matches!(
            skill.id.as_str(),
            "ByrnabasTornadoLightningPlayer" | "ByrnabasTornadoColdPlayer"
        )
    {
        return skill;
    }
    let element = item
        .variant_selection
        .group_selections
        .get(&1)
        .and_then(|&id| usize::try_from(id.checked_sub(1)?).ok())
        .and_then(|idx| item.variants.get(idx))
        .map(String::as_str)
        .or_else(|| byrnabas_immunity_element(item, parser));
    let target = match element {
        Some("Cold") => Some("ByrnabasTornadoColdPlayer"),
        Some("Lightning") => Some("ByrnabasTornadoLightningPlayer"),
        _ => None,
    };
    target.and_then(|id| data.skill_by_id(id)).unwrap_or(skill)
}

pub(super) fn item_grants<'a>(
    (data, parser): (&'a GameDataBundle, &ModParser),
    raw: &RawItem,
    slot: &'a str,
    item: &Item,
    equipment: &EquipmentGrants<'a>,
) -> Vec<ItemSkill<'a>> {
    let lines: Vec<_> = item
        .active_lines()
        .into_iter()
        .filter(|line| !line.has(LineFlag::Disabled) && !equipment.is_default_implicit(item, line))
        .map(ModLine::text)
        .collect();
    let display_skill = |name: &str| {
        let grant: &CharacterSkillDisplayMod = equipment.display_for_name(name)?;
        data.skill_by_id(&grant.skill_id)
    };
    skills_of_lines(&lines, data, display_skill)
        .into_iter()
        .map(|(skill, level, supports, original)| {
            let skill = resolve_byrnabas_storm_caster(item, skill, data, parser);
            let source = item_source(raw, parser);
            let legacy = (skill.id != original.id).then(|| LegacyGrant {
                source: source.clone(),
                slot,
                skill_id: &original.id,
            });
            ItemSkill {
                skill,
                level,
                source,
                slot,
                supports,
                legacy,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{SkillLine, skill_line};

    #[test]
    fn lines_name_the_granted_skill() {
        let grants = |name: &str, level, supports| {
            Some(SkillLine::Grants {
                name: name.to_owned(),
                level,
                supports,
            })
        };
        assert_eq!(
            skill_line("Grants Skill: Level 12 Skeletal Warrior Minion"),
            grants("skeletal warrior minion", 12, true)
        );
        assert_eq!(
            skill_line("Grants Skill: Sorcery Ward"),
            grants("sorcery ward", 1, true)
        );
        assert_eq!(
            skill_line("Curse Enemies with Enfeeble on Block"),
            grants("enfeeble", 1, false)
        );
        assert_eq!(
            skill_line("Grants Skill: Spear Throw"),
            grants("spear throw", 1, true)
        );
        assert_eq!(
            skill_line("Curse Enemies with Enfeeble on you or allies"),
            None
        );
    }

    #[test]
    fn trigger_lines_name_the_skill() {
        let triggers = |name: &str| Some(SkillLine::Triggers(name.to_owned()));
        assert_eq!(
            skill_line("Trigger Lightning Bolt Skill on Critical Hit"),
            triggers("lightning bolt")
        );
        assert_eq!(
            skill_line("Trigger Decompose every 1.5 metres travelled"),
            triggers("decompose")
        );
        assert_eq!(
            skill_line("Trigger Elemental Storm on Critical Hit with Spells"),
            None
        );
    }

    #[test]
    fn byrnabas_resolves_storm_caster_element_from_group_or_immunity() -> Result<(), String> {
        use super::super::tests::skill_entry;
        use pob_data_gen::game_data::GameDataBundle;

        let data: GameDataBundle =
            serde_json::from_value(pob_fixtures::complete_game_data(serde_json::json!({
                "game": "poe2",
                "upstream_commit": "t",
                "bases": [],
                "gems": [{
                    "id": "Metadata/Items/Gems/SkillGemArmourPiercingRounds",
                    "name": "Armour Piercing Rounds",
                    "granted_effect_id": "ArmourPiercingBoltsAmmoPlayer",
                    "secondary_granted_effect_id": null,
                    "additional_granted_effect_ids": [],
                    "tags": [], "gem_family": null, "req_str": 0, "req_dex": 0, "req_int": 0,
                    "natural_max_level": 20, "is_support": false
                }],
                "skills": [
                    skill_entry("ByrnabasTornadoColdPlayer", "Storm Caster", 1),
                    skill_entry("ByrnabasTornadoLightningPlayer", "Storm Caster", 1),
                    skill_entry("ArmourPiercingBoltsAmmoPlayer", "Load Armour Piercing Rounds", 1)
                ]
            })))
            .map_err(|e| e.to_string())?;

        let parser = crate::mod_parser::ModParser::empty();
        let cold_skill = &data.skills[0];
        let lightning_skill = &data.skills[1];
        let cold_grouped = crate::item::parse_item(
            "Rarity: UNIQUE\nByrnabas\nWide Belt\nVariant: Lightning\nVariant: Cold\n\
             Selected Variant Group: 1 = 2\nImplicits: 1\n\
             {variant:1,2}{group:1}Grants Skill: Level 11 Storm Caster\n",
            &parser,
        );
        assert_eq!(
            super::resolve_byrnabas_storm_caster(&cold_grouped, lightning_skill, &data, &parser).id,
            "ByrnabasTornadoColdPlayer"
        );

        let cold_imported = crate::item::parse_item(
            "Rarity: UNIQUE\nByrnabas\nWide Belt\nImplicits: 1\n\
             Grants Skill: Level 11 Storm Caster\nCannot be Chilled\n",
            &parser,
        );
        assert_eq!(
            super::resolve_byrnabas_storm_caster(&cold_imported, lightning_skill, &data, &parser)
                .id,
            "ByrnabasTornadoColdPlayer"
        );

        let lightning_imported = crate::item::parse_item(
            "Rarity: UNIQUE\nByrnabas\nWide Belt\nImplicits: 1\n\
             Grants Skill: Level 11 Storm Caster\nCannot be Shocked\n",
            &parser,
        );
        assert_eq!(
            super::resolve_byrnabas_storm_caster(&lightning_imported, cold_skill, &data, &parser)
                .id,
            "ByrnabasTornadoLightningPlayer"
        );

        assert_eq!(
            super::skill_named(&data, "load armour piercing rounds").map(|s| s.id.as_str()),
            Some("ArmourPiercingBoltsAmmoPlayer")
        );
        Ok(())
    }
}
