//! Skill flags (`skillFlags`) and the query context (`skillCfg`) that they give.

use std::collections::BTreeSet;

use pob_core::Game;
use pob_core::mod_db::{EvalConfig, KeywordFlags, ModFlags};
use pob_data_gen::game_data::SkillPartDef;

use super::super::super::buffs::gems;
use super::super::super::setup::Env;
use super::super::super::weapon::WeaponData;
use super::{MainSkill, SkillActor};
use crate::mod_parser::weapons::{WEAPON_1H, WEAPON_2H, WEAPON_MELEE, WEAPON_RANGED};

const DEFAULT_MELEE_DISTANCE: f64 = 15.0;
const DEFAULT_PROJECTILE_DISTANCE: f64 = 40.0;

/// Weapon flags of a weapon that counts as every one handed melee weapon type.
const ALL_ONE_HANDED: [ModFlags; 5] = [
    ModFlags::AXE,
    ModFlags::CLAW,
    ModFlags::DAGGER,
    ModFlags::MACE,
    ModFlags::SWORD,
];

/// `data.weaponTypeInfo[type].melee`. Unarmed attacks are melee attacks.
fn is_melee_weapon(weapon: &WeaponData) -> bool {
    weapon.item_type == "None" || weapon.type_info.as_ref().is_some_and(|kind| kind.melee)
}

impl<'a> MainSkill<'a> {
    /// Sets the skill flags: the base flags of the skill, then the flags of the supports, the
    /// selected part, the weapon, and the stats (`CalcActiveSkill.lua`).
    pub(super) fn resolve_flags(&mut self, env: &Env<'_>) {
        let mut flags: BTreeSet<String> = self
            .skill
            .stat_sets
            .first()
            .map_or_default(|set| set.base_flags.iter().cloned().collect());
        if ["Attack", "Damage", "Projectile"]
            .iter()
            .any(|name| self.has_type(name))
        {
            flags.insert("hit".to_owned());
        }
        if self.actor == SkillActor::Player {
            let added = self.supports.iter().flat_map(|s| &s.skill.add_flags);
            flags.extend(added.cloned());
        }
        self.set_part_flags(&mut flags);
        self.set_weapon_flags(&mut flags);
        flags.extend(self.stat_flags(env));
        if flags.contains("projectile") && !flags.contains("melee") {
            flags.insert("chaining".to_owned());
        }
        self.flags = flags;
    }

    /// The selected part of a skill with two or more parts.
    fn selected_part(&self) -> Option<&'a SkillPartDef> {
        let index = usize::try_from(self.effect.skill_part?)
            .ok()?
            .checked_sub(1)?;
        self.skill.parts.get(index)
    }

    /// Name of the selected part of a skill with two or more parts (`skillPartName`).
    pub(in crate::calc::offense) fn part_name(&self) -> Option<&'a str> {
        self.selected_part().map(|part| part.name.as_str())
    }

    /// Sets and clears the flags of the selected part.
    fn set_part_flags(&self, flags: &mut BTreeSet<String>) {
        let part = self.selected_part();
        for (flag, &on) in part.iter().flat_map(|part| &part.flags) {
            if on {
                flags.insert(flag.clone());
            } else {
                flags.remove(flag);
            }
        }
    }

    /// An attack that can be melee and projectile is the one that the weapon uses.
    fn set_weapon_flags(&self, flags: &mut BTreeSet<String>) {
        let attacks = flags.contains("attack") || flags.contains("dotFromAttack");
        let Some(weapon) = self
            .weapon
            .as_ref()
            .filter(|_| attacks && !flags.contains("shieldAttack"))
        else {
            return;
        };
        if flags.contains("melee") && flags.contains("projectile") {
            flags.remove(if is_melee_weapon(weapon) {
                "projectile"
            } else {
                "melee"
            });
        }
    }

    /// The flags that the stats of the skill set (`skillFlag` of `SkillStatMap.lua`).
    fn stat_flags(&self, env: &Env<'_>) -> impl Iterator<Item = String> {
        let local_map = self.skill.stat_sets.first().map(|set| &set.stat_map);
        self.stats(env)
            .into_iter()
            .filter(|(_, value)| *value != 0.0)
            .filter_map(move |(stat, _)| {
                local_map
                    .and_then(|map| map.get(&stat))
                    .or_else(|| env.constants.skill_stat_map.get(&stat))?
                    .skill_flag
                    .clone()
            })
    }

    /// The skill flags (`skillFlags`).
    pub(in super::super) const fn flags(&self) -> &BTreeSet<String> {
        &self.flags
    }

    /// True when the skill has a skill flag (`skillFlags`).
    pub(in super::super) fn has_flag(&self, name: &str) -> bool {
        self.flags.contains(name)
    }

    /// True for traps, mines, and totems (`skillFlags.trap`, `mine`, and `totem`).
    pub(in super::super) fn is_ground_skill(&self) -> bool {
        ["trap", "mine", "totem"]
            .iter()
            .any(|name| self.has_flag(name))
    }

    /// True for attack skills.
    pub(in super::super::super) fn is_attack(&self) -> bool {
        self.has_flag("attack")
    }

    /// True for the off-hand pass of a dual-wielded attack.
    pub(in super::super) const fn is_off_hand(&self) -> bool {
        self.off_hand
    }

    fn weapon_flags(&self) -> ModFlags {
        let Some(weapon) = self
            .weapon
            .as_ref()
            .filter(|_| self.is_attack() || self.has_flag("dotFromAttack"))
        else {
            return ModFlags::NONE;
        };
        if weapon.item_type == "None" {
            return ModFlags::UNARMED;
        }
        let Some(kind) = &weapon.type_info else {
            return ModFlags::NONE;
        };
        let flag = if weapon.counts_as_all_1h {
            ALL_ONE_HANDED
                .into_iter()
                .fold(ModFlags::NONE, |all, one| all | one)
        } else {
            kind.mod_flag(Game::Poe1)
        };
        let class_bits = if kind.one_hand { WEAPON_1H } else { WEAPON_2H }
            | if kind.melee {
                WEAPON_MELEE
            } else {
                WEAPON_RANGED
            };
        flag | ModFlags::WEAPON | class_bits
    }

    fn mod_flags(&self) -> ModFlags {
        let mut flags = if self.is_attack() {
            ModFlags::ATTACK
        } else if self.has_flag("spell") {
            ModFlags::CAST | ModFlags::SPELL
        } else {
            ModFlags::CAST
        };
        if self.has_flag("hit") {
            flags |= ModFlags::HIT;
        }
        if self.has_flag("melee") {
            flags |= ModFlags::MELEE;
        } else if self.has_flag("projectile") {
            flags |= ModFlags::PROJECTILE;
        }
        if self.has_flag("area") {
            flags |= ModFlags::AREA;
        }
        if flags.contains(ModFlags::MELEE | ModFlags::HIT) {
            flags |= ModFlags::MELEE_HIT;
        }
        flags | self.weapon_flags()
    }

    fn keyword_flags(&self, flags: ModFlags) -> KeywordFlags {
        let mut keywords = gems::type_keywords(&self.skill_types);
        let ground = ["totem", "trap", "mine"]
            .into_iter()
            .zip([KeywordFlags::TOTEM, KeywordFlags::TRAP, KeywordFlags::MINE])
            .find_map(|(name, keyword)| self.has_flag(name).then_some(keyword));
        for (on, keyword) in [
            (self.has_flag("hit"), KeywordFlags::HIT),
            (flags.contains(ModFlags::BOW), KeywordFlags::BOW),
            (self.has_flag("brand"), KeywordFlags::BRAND),
            (self.has_flag("arrow"), KeywordFlags::ARROW),
            (self.has_type("Attack"), KeywordFlags::ATTACK),
            (
                self.has_type("Spell") && !self.has_flag("cast"),
                KeywordFlags::SPELL,
            ),
        ] {
            if on {
                keywords |= keyword;
            }
        }
        keywords | ground.unwrap_or(KeywordFlags::NONE)
    }

    /// Query context for the skill (`skillCfg`).
    pub(in super::super::super) fn config(&self) -> EvalConfig {
        let flags = self.mod_flags();
        let mut conditions = std::collections::HashMap::new();
        if self.is_attack() {
            let hand = if self.off_hand {
                "OffHandAttack"
            } else {
                "MainHandAttack"
            };
            conditions.insert(hand.to_owned(), true);
        }
        // A modifier for a skill also applies to its Vaal skill.
        let name = &self.skill.name;
        EvalConfig {
            flags,
            keyword_flags: self.keyword_flags(flags),
            skill_types: gems::type_ids_of(&self.skill_types),
            conditions,
            skill_name: Some(name.strip_prefix("Vaal ").unwrap_or(name).to_owned()),
            summon_skill_name: self.summon_name.clone(),
            skill_id: Some(self.skill.id.clone()),
            slot_name: self.slot.clone(),
            gem_keywords: self.gem_keywords.clone(),
            skill_part: self.effect.skill_part,
            ..EvalConfig::default()
        }
    }

    /// Effective skill distance for `DistanceRamp` and `MeleeProximity`
    /// (`CalcActiveSkill.lua:491,510`). `None` when the mode leaves out effects on the enemy.
    pub(in super::super) fn skill_distance(&self, env: &Env<'_>) -> Option<f64> {
        let (key, default) = if self.is_melee() {
            ("meleeDistance", DEFAULT_MELEE_DISTANCE)
        } else {
            ("projectileDistance", DEFAULT_PROJECTILE_DISTANCE)
        };
        env.mode
            .effective()
            .then(|| env.config.number(key).unwrap_or(default))
    }

    /// True when the skill uses melee flags (and is not overridden to ranged by a ranged weapon).
    pub(in super::super) fn is_melee(&self) -> bool {
        self.has_flag("melee")
    }

    /// True when the skill behaves as a projectile skill (ranged or non-melee-locked).
    pub(in super::super) fn is_projectile(&self) -> bool {
        self.has_flag("projectile")
    }
}
