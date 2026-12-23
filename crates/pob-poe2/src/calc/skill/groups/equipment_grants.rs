//! Default equipment skills for the two hands of a weapon set.

use std::collections::BTreeMap;

use pob_core::build_xml::RawItem;
use pob_data_gen::game_data::{BaseItemDef, CharacterSkillDisplayMod, GameDataBundle};

use super::item_skills::{
    ItemSkill, LegacyGrant, SlotItems, WEAPON_SLOTS, item_grants, item_source,
};
use crate::calc::items::find_base;
use crate::calc::setup::weapon_sets::DEFAULT_ATTACK_SOURCE;
use crate::calc::skill::default_attack::{default_attack_level, weapon_attack_ids};
use crate::item::{Item, LineFlag, ModLine};

const PARRY_SWORD_TWO_HAND: &str = "ParrySwordTwoHandPlayer";

/// The first active equipment skill implicit belongs to the weapon set. Other grants belong to
/// the item.
pub(super) struct EquipmentGrants<'a> {
    displays: Option<&'a BTreeMap<String, CharacterSkillDisplayMod>>,
    implicit: Option<(&'a CharacterSkillDisplayMod, bool)>,
}

impl<'a> EquipmentGrants<'a> {
    pub(super) fn new(data: &'a GameDataBundle, base: Option<&BaseItemDef>, item: &Item) -> Self {
        let displays = base.and_then(|base| data.character_skill_display_mods.get(&base.item_type));
        let implicit = displays.and_then(|displays| {
            item.implicit_lines.iter().find_map(|line| {
                let display = displays.get(&line.line.to_lowercase())?;
                item.is_line_active(line)
                    .then_some((display, line.has(LineFlag::Disabled)))
            })
        });
        Self { displays, implicit }
    }

    pub(super) fn display_for_name(&self, name: &str) -> Option<&'a CharacterSkillDisplayMod> {
        self.displays?.get(&format!("grants skill: {name}"))
    }

    pub(super) fn is_default_implicit(&self, item: &Item, line: &ModLine) -> bool {
        let Some((selected, _)) = self.implicit else {
            return false;
        };
        self.displays
            .and_then(|displays| displays.get(&line.line.to_lowercase()))
            .is_some_and(|display| display == selected)
            && item
                .implicit_lines
                .iter()
                .any(|other| std::ptr::eq(other, line))
    }

    fn display(&self, base: &BaseItemDef, grants: &[ItemSkill<'_>]) -> Option<DisplaySkill<'a>> {
        for skill in grants {
            if let Some(display) = self.display_for_name(&skill.skill.name.to_lowercase())
                && self
                    .implicit
                    .is_none_or(|(implicit, _)| implicit == display)
            {
                return Some(DisplaySkill {
                    display,
                    disabled: true,
                    granted: true,
                });
            }
        }
        let (display, disabled) = self.implicit.or_else(|| {
            let displays = self.displays?;
            let implicit = base.implicit.as_deref()?;
            let display = implicit
                .lines()
                .find_map(|line| displays.get(&line.to_lowercase()))?;
            Some((display, false))
        })?;
        Some(DisplaySkill {
            display,
            disabled,
            granted: false,
        })
    }
}

struct DisplaySkill<'a> {
    display: &'a CharacterSkillDisplayMod,
    disabled: bool,
    granted: bool,
}

impl<'a> DisplaySkill<'a> {
    fn apply(&self, skills: &mut Vec<&'a str>, data: &GameDataBundle) {
        let id = self.display.skill_id.as_str();
        if self.disabled {
            if let Some(index) = skills.iter().position(|skill| *skill == id) {
                skills.remove(index);
            }
        } else if !data
            .character_melee_skills
            .values()
            .flat_map(BTreeMap::values)
            .flatten()
            .any(|skill| skill == id)
        {
            skills.push(id);
        }
    }
}

struct Hand<'a> {
    raw: &'a RawItem,
    base: &'a BaseItemDef,
    skill: Option<DisplaySkill<'a>>,
    slot: &'a str,
}

impl Hand<'_> {
    fn class(&self) -> &str {
        let base = self.base;
        if base.item_type == "Shield" {
            return [
                ("buckler", "Buckler"),
                ("targe", "Targe"),
                ("crest", "CrestShield"),
            ]
            .into_iter()
            .find_map(|(tag, class)| base.tags.iter().any(|value| value == tag).then_some(class))
            .unwrap_or("TowerShield");
        }
        if base.item_type == "Trap" {
            return "TrapTool";
        }
        if base.weapon.is_some() {
            return base.sub_type.as_deref().unwrap_or(&base.item_type);
        }
        "Unarmed"
    }
}

impl<'a> SlotItems<'a, '_> {
    fn hand(&self, slot: &'a str) -> Option<Hand<'a>> {
        let raw = self.equipped(slot).filter(|_| self.is_valid(slot))?;
        let item = Item::from_raw_item(raw, Some(self.data), self.parser);
        let base = find_base(self.data, &item)?;
        let equipment = EquipmentGrants::new(self.data, Some(base), &item);
        let grants = item_grants((self.data, self.parser), raw, slot, &item, &equipment);
        Some(Hand {
            raw,
            base,
            skill: equipment.display(base, &grants),
            slot,
        })
    }

    /// The default skills of the main hand and off hand of each available weapon set.
    pub(super) fn default_attacks(&self) -> Vec<ItemSkill<'a>> {
        let mut skills = Vec::new();
        for (&[main, off], _) in WEAPON_SLOTS.iter().zip(1..=self.weapon_set_count) {
            let main_item = self.hand(main);
            let off_item = self.hand(off);
            let (main_ids, off_ids) = default_ids(self.data, main_item.as_ref(), off_item.as_ref());
            for (ids, slot) in [(main_ids, main), (off_ids, off)] {
                for id in ids {
                    let Some(skill) = self.data.skill_by_id(id) else {
                        continue;
                    };
                    let legacy = [off_item.as_ref(), main_item.as_ref()]
                        .into_iter()
                        .flatten()
                        .find(|hand| {
                            hand.skill
                                .as_ref()
                                .is_some_and(|display| display.display.skill_id == id)
                        })
                        .map(|hand| LegacyGrant {
                            source: item_source(hand.raw, self.parser),
                            slot: hand.slot,
                            skill_id: if skill.name == "Parry" {
                                PARRY_SWORD_TWO_HAND
                            } else {
                                id
                            },
                        });
                    skills.push(ItemSkill {
                        skill,
                        level: default_attack_level(skill, self.doc.meta.level),
                        source: DEFAULT_ATTACK_SOURCE.to_owned(),
                        slot,
                        supports: true,
                        legacy,
                    });
                }
            }
        }
        skills
    }
}

fn default_ids<'a>(
    data: &'a GameDataBundle,
    main: Option<&Hand<'a>>,
    off: Option<&Hand<'a>>,
) -> (Vec<&'a str>, Vec<&'a str>) {
    let off_class = off.map_or("Unarmed", Hand::class);
    let mut main_ids: Vec<_> =
        weapon_attack_ids(data, main.map_or("Unarmed", Hand::class), off_class)
            .iter()
            .map(String::as_str)
            .collect();
    let mut off_ids: Vec<_> = data
        .character_melee_skills
        .get("Any")
        .and_then(|row| row.get(off_class))
        .into_iter()
        .flatten()
        .map(String::as_str)
        .collect();
    if let Some(display) = main.and_then(|hand| hand.skill.as_ref())
        && (!display.display.off_hand_only || display.granted)
    {
        display.apply(&mut main_ids, data);
    }
    let off_display = off.and_then(|hand| hand.skill.as_ref());
    if off.is_some_and(|hand| hand.base.item_type == "Shield") {
        off_ids.clear();
        if let Some(display) = off_display.filter(|display| !display.disabled) {
            off_ids.push(&display.display.skill_id);
        }
    } else if let Some(display) = off_display {
        if display.display.off_hand_only && main_ids.contains(&display.display.skill_id.as_str()) {
            display.apply(&mut main_ids, data);
        } else {
            display.apply(&mut off_ids, data);
        }
    }
    (main_ids, off_ids)
}
