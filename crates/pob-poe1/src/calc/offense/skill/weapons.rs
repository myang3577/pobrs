//! Weapons that a skill attacks with (`getWeaponFlags` and the weapon rules of
//! `CalcActiveSkill.lua`).

use super::super::super::setup::Env;
use super::super::super::weapon::{self, WeaponData};
use super::MainSkill;
use pob_core::mod_db::{EvalConfig, ModStore};

/// Unarmed weapon data by class id (`data.unarmedWeaponData`): maximum physical damage.
const UNARMED_MAX: [f64; 7] = [6.0, 8.0, 5.0, 5.0, 6.0, 6.0, 5.0];
const UNARMED_MIN: f64 = 2.0;
const UNARMED_RATE: f64 = 1.2;

impl MainSkill<'_> {
    /// True when the skill and each of its supports can use the weapon (`getWeaponFlags`).
    fn accepts(&self, weapon: &WeaponData) -> bool {
        let supports = self.supports.iter().map(|support| support.skill);
        std::iter::once(self.skill)
            .chain(supports)
            .map(|skill| &skill.weapon_types)
            .filter(|types| !types.is_empty())
            .all(|types| {
                types.contains(&weapon.item_type)
                    || (weapon.counts_as_all_1h
                        && types
                            .iter()
                            .any(|name| weapon::ONE_HANDED_MELEE.contains(&name.as_str())))
            })
    }

    /// The wielded off hand weapon, if it is a real weapon (not a shield).
    fn off_hand_weapon<'e>(env: &'e Env<'_>) -> Option<&'e WeaponData> {
        env.off_hand_weapon()
            .filter(|weapon| weapon::type_info(&weapon.item_type).is_some())
    }

    /// Why the equipped items cannot use the skill, which disables it upstream (`disableReason`,
    /// `CalcActiveSkill.lua:303-381`). `None` when they can.
    pub(super) fn equipment_disable_reason(&self, env: &Env<'_>) -> Option<&'static str> {
        let mut reason = None;
        if (self.has_type("RequiresShield") || self.has_flag("shieldAttack")) && !has_shield(env) {
            reason = Some("This skill requires a Shield");
        }
        if self.has_type("RequiresStaff") && !has_staff(env) {
            reason = Some("This skill requires a Staff");
        }
        self.weapon_disable_reason(env, reason)
    }

    /// Why a wielded weapon cannot use the skill, after the reason `earlier` of the rules before
    /// (`CalcActiveSkill.lua:351-381`). A dual wield only skill also needs a weapon in each hand.
    /// `None` when the weapons can use the skill and `earlier` is `None`.
    pub(super) fn weapon_disable_reason(
        &self,
        env: &Env<'_>,
        earlier: Option<&'static str>,
    ) -> Option<&'static str> {
        if self.has_flag("shieldAttack") {
            return earlier;
        }
        let dual_wield_only = self.has_type("DualWieldOnly");
        // Weapons that a skill disables still decide which skills are usable.
        let wielded = env.item("Weapon 1").and_then(|item| item.weapon.as_ref());
        let main_hand = match wielded.or(self.weapon.as_ref()) {
            Some(weapon) if !dual_wield_only || weapon::type_info(&weapon.item_type).is_some() => {
                self.accepts(weapon)
            }
            _ => !dual_wield_only,
        };
        let mut reason = if main_hand {
            earlier
        } else {
            Some("Main Hand weapon is not usable with this skill")
        };
        match Self::off_hand_weapon(env) {
            Some(weapon) if !self.accepts(weapon) => {
                reason = reason.or(Some("Off Hand weapon is not usable with this skill"));
            }
            Some(weapon) => {
                let other_type = wielded.or(self.weapon.as_ref()).is_some_and(|main| {
                    weapon::type_info(&main.item_type).is_some()
                        && self.needs_other_type(main, weapon)
                });
                if other_type {
                    reason = reason.or(Some("Weapon Types Need to be Different"));
                }
            }
            None if dual_wield_only => {
                reason = reason.or(Some("Off Hand weapon is not usable with this skill"));
            }
            None if reason.is_some() => reason = Some("No usable weapon equipped"),
            None => {}
        }
        reason
    }

    /// Whether the skill needs an off hand weapon of another type than the main hand weapon
    /// (`DualWieldRequiresDifferentTypes`, `CalcActiveSkill.lua:364`).
    fn needs_other_type(&self, main: &WeaponData, off: &WeaponData) -> bool {
        self.has_type("DualWieldRequiresDifferentTypes")
            && main.item_type == off.item_type
            && !main.counts_as_all_1h
            && !off.counts_as_all_1h
    }

    /// The off hand pass when the attack uses both weapons (`skillFlags.bothWeaponAttack`).
    pub(in super::super) fn off_hand_pass(&self, env: &Env<'_>) -> Option<Self> {
        let main = self.weapon.as_ref()?;
        let off = Self::off_hand_weapon(env)?;
        if !self.is_attack()
            || self.off_hand
            || self.has_flag("forceMainHand")
            || weapon::type_info(&main.item_type).is_none()
            || !self.accepts(off)
            || self.needs_other_type(main, off)
        {
            return None;
        }
        Some(Self {
            weapon: Some(off.clone()),
            off_hand: true,
            ..self.clone()
        })
    }

    /// Attacks with the shield in the off hand (`skillFlags.shieldAttack`). The gem level gives the
    /// attack time and the critical strike chance, and the skill stats give the damage.
    pub(super) fn use_shield(&mut self) {
        let attack_time = self.level.and_then(|l| l.attack_time);
        self.off_hand = true;
        self.weapon = Some(WeaponData {
            item_type: "Shield".to_owned(),
            damage: [(0.0, 0.0); 5],
            attack_rate: attack_time.map_or(1.0, |time| 1000.0 / time),
            attack_speed_inc: 0.0,
            crit_chance: self.level.and_then(|l| l.crit_chance).unwrap_or(0.0),
            range: None,
            range_bonus: 0.0,
            counts_as_all_1h: false,
        });
    }
}

/// Whether the character has a shield in the off hand.
pub(super) fn has_shield(env: &Env<'_>) -> bool {
    env.item("Weapon 2")
        .is_some_and(|item| item.item_type == "Shield")
}

/// Whether the character has a staff in the main hand.
fn has_staff(env: &Env<'_>) -> bool {
    env.item("Weapon 1")
        .is_some_and(|item| item.item_type == "Staff")
}

/// Main hand weapon, or the class unarmed attack.
pub(in crate::calc) fn main_hand(env: &Env<'_>) -> Option<WeaponData> {
    // Manifested Dancing Dervishes replace the main hand with the class unarmed attack
    // (`CalcPerform.lua:3584-3590`). The skill keeps the flags of the wielded weapon, which
    // upstream sets before.
    let disabled = env.db.flag(&["DisableWeapons"], &EvalConfig::default());
    main_hand_of(env, disabled)
}

/// Main hand weapon that upstream sets in `CalcSetup` (`CalcSetup.lua:1623`), before
/// Manifested Dancing Dervishes replace it.
pub(in crate::calc) fn wielded_main_hand(env: &Env<'_>) -> Option<WeaponData> {
    main_hand_of(env, false)
}

/// Main hand weapon, or the class unarmed attack when there is none or `disabled`.
fn main_hand_of(env: &Env<'_>, disabled: bool) -> Option<WeaponData> {
    let wielded = env.item("Weapon 1").and_then(|item| item.weapon.clone());
    if let Some(weapon) = wielded.as_ref().filter(|_| !disabled) {
        return Some(weapon.clone());
    }
    let max = usize::try_from(env.class_id)
        .ok()
        .and_then(|i| UNARMED_MAX.get(i))
        .copied()?;
    let mut damage = [(0.0, 0.0); 5];
    damage[0] = (UNARMED_MIN, max);
    let (item_type, counts_as_all_1h) = wielded.map_or_else(
        || ("None".to_owned(), false),
        |weapon| (weapon.item_type, weapon.counts_as_all_1h),
    );
    Some(WeaponData {
        item_type,
        damage,
        attack_rate: UNARMED_RATE,
        attack_speed_inc: 0.0,
        crit_chance: 0.0,
        range: None,
        range_bonus: 0.0,
        counts_as_all_1h,
    })
}
