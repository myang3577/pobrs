//! The skills that items grant (`Item.lua:2984-3003`, `CalcSetup.lua:1274-1284`).

use pob_core::build_xml::{BuildDocument, RawItem};
use pob_data_gen::game_data::{GameDataBundle, SkillDef};

use crate::calc::items::{find_base, unscaled_lines, valid_slot, weapon_slot_set};
use crate::calc::setup::active_item_set;
use crate::calc::setup::weapon_sets::DEFAULT_ATTACK_SOURCE;
use crate::calc::skill::default_attack::{default_attack_level, weapon_attack_ids};
use crate::item::{Item, Rarity};

/// Slots in the order in which upstream reads the skills of their items.
const SLOTS: [&str; 22] = [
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
    "Flask 1",
    "Flask 2",
    "Prospero's Coin 1",
    "Prospero's Coin 2",
];

/// Weapon slots of each weapon set.
const WEAPON_SLOTS: [[&str; 2]; 3] = [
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
            // The default attack of a spear, which is not a skill of the item.
            None if rest == "spear throw" => None,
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

/// The skill that `Grants Skill: <name>` grants (`gemIdLookup`, `ModParser.lua:2181-2194`). A
/// support and a triggered version can have the name of another skill.
pub(in crate::calc) fn skill_named<'a>(
    data: &'a GameDataBundle,
    name: &str,
) -> Option<&'a SkillDef> {
    skills_named(data, name)
        .rfind(|skill| !skill.is_support && !is_triggered_version(skill))
        .or_else(|| skills_named(data, name).next())
}

/// The skills that the lines of `item` grant, each with its level and whether supports can
/// support it.
fn skills_of_lines<'a>(
    lines: &[String],
    data: &'a GameDataBundle,
) -> Vec<(&'a SkillDef, u32, bool)> {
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
                Some((skill, *level, *supports))
            }
            SkillLine::Bloodbarrier => Some((data.skill_by_id("BloodbarrierPlayer")?, 1, false)),
            SkillLine::Triggers(_) => None,
        })
        .collect()
}

/// Whether the item can have a [`SkillLine::Grants`] line. Reading the lines of an item is slow.
/// Source of the socket group of a skill of `item` (`modSource`, `Item.lua:1427-1429`).
fn item_source(item: &RawItem) -> String {
    let parsed = Item::from_raw_item(item, None);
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
    /// Number of weapon sets available (`2`, or `3` with `AdditionalWeaponSet` or set 3 active).
    pub weapon_set_count: usize,
    /// Whether the passives set a flag.
    pub has_flag: &'f dyn Fn(&str) -> bool,
}

impl<'a> SlotItems<'a, '_> {
    /// The item in `slot`, also when it does not count.
    fn equipped(&self, slot: &str) -> Option<&'a RawItem> {
        let set = active_item_set(self.doc)?;
        let entry = set.slots.iter().find(|entry| entry.name == slot)?;
        self.doc.items.iter().find(|item| item.id == entry.item_id)
    }

    /// Whether the item in `slot` counts.
    fn is_valid(&self, slot: &str) -> bool {
        if weapon_slot_set(slot)
            .is_some_and(|set| usize::try_from(set).unwrap_or(0) > self.weapon_set_count)
        {
            return false;
        }
        active_item_set(self.doc).is_some_and(|set| {
            let entry = set.slots.iter().find(|entry| entry.name == slot);
            entry.is_some_and(|entry| valid_slot(self.doc, set, entry, self.data, self.has_flag))
        })
    }

    /// Class of the item in `slot` for its default attack. An item that is not a weapon is unarmed
    /// (`getCharacterMeleeSkillClass`, `CalcSetup.lua:707-716`).
    fn weapon_class(&self, slot: &str) -> &'a str {
        let base = self
            .equipped(slot)
            .filter(|_| self.is_valid(slot))
            .and_then(|item| find_base(self.data, &Item::from_raw_item(item, Some(self.data))));
        match base {
            Some(base) if base.tags.iter().any(|tag| tag == "buckler") => "Buckler",
            Some(base) if base.weapon.is_some() => {
                base.sub_type.as_deref().unwrap_or(&base.item_type)
            }
            _ => "Unarmed",
        }
    }

    /// The default attacks of the weapons of available weapon sets (`CalcSetup.lua:1905-1922`).
    pub(super) fn default_attacks(&self) -> Vec<ItemSkill<'a>> {
        let mut skills = Vec::new();
        for [main, off] in &WEAPON_SLOTS[..self.weapon_set_count.min(WEAPON_SLOTS.len())] {
            let attacks =
                weapon_attack_ids(self.data, self.weapon_class(main), self.weapon_class(off));
            skills.extend(
                attacks
                    .iter()
                    .filter_map(|id| self.data.skill_by_id(id))
                    .map(|skill| ItemSkill {
                        skill,
                        level: default_attack_level(skill, self.doc.meta.level),
                        source: DEFAULT_ATTACK_SOURCE.to_owned(),
                        slot: main,
                        supports: true,
                    }),
            );
        }
        skills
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
            let lines = unscaled_lines(item);
            for (skill, level, supports) in skills_of_lines(&lines, self.data) {
                skills.push(ItemSkill {
                    skill,
                    level,
                    source: item_source(item),
                    slot,
                    supports,
                });
            }
        }
        skills
    }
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
        assert_eq!(skill_line("Grants Skill: Spear Throw"), None);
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
}
