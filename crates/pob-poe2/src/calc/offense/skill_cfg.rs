//! Builds `EvalConfig` from `stat_set.base_flags`, `skill_types`, weapon, and hand
//! (`CalcActiveSkill` upstream), and sets the conditions that the use of a skill gives.

use std::collections::BTreeSet;

use pob_core::mod_db::{EvalConfig, KeywordFlags, ModFlags};
use pob_data_gen::game_data::SkillDef;

use super::super::items::Weapon;
use super::super::setup::Env;
use super::super::skill::{self, SkillSetup};

pub(super) fn is_ranged_weapon(kind: &str) -> bool {
    matches!(kind, "Bow" | "Crossbow" | "Wand" | "Trap")
}

/// Whether the skill only inflicts Ailments as though it hits. Such a hit cannot be avoided and
/// deals no damage itself.
pub(in crate::calc) fn is_fake_hit(cfg: &EvalConfig) -> bool {
    cfg.base_flags.contains("fakeHit")
}

/// Simulated hits can inflict only the ailment selected by the skill.
pub(super) fn allows_ailment(setup: &SkillSetup, cfg: &EvalConfig, ailment: &str) -> bool {
    !is_fake_hit(cfg)
        || setup
            .text_data
            .get("fakeHitAilment")
            .is_some_and(|allowed| allowed == ailment)
}

/// Whether the skill hits with the damage, the speed, and the crit chance of a weapon or an unarmed
/// hand. A non-weapon attack has the modifiers of attacks, and its own damage.
pub(in crate::calc) fn is_weapon_attack(cfg: &EvalConfig) -> bool {
    cfg.base_flags.contains("attack")
}

fn weapon_flags(kind: &str) -> ModFlags {
    const MELEE: u64 = 0x1_0000_0000;
    const RANGED: u64 = 0x2_0000_0000;
    const ONE_HAND: u64 = 0x4_0000_0000;
    const TWO_HAND: u64 = 0x8_0000_0000;
    let kinds: [(&str, u64); 15] = [
        ("Sword", 0x40_0000),
        ("Axe", 0x1_0000),
        ("Mace", 0x10_0000),
        ("Dagger", 0x8_0000),
        ("Claw", 0x4_0000),
        ("Bow", 0x2_0000),
        ("Crossbow", 0x400_0000),
        ("Flail", 0x800_0000),
        ("Spear", 0x1000_0000),
        ("Warstaff", 0x2000_0000),
        ("Staff", 0x20_0000),
        ("Quarterstaff", 0x20_0000),
        ("Talisman", 0x4000_0000),
        ("Trap", 0x8000_0000),
        ("Wand", 0x80_0000),
    ];
    let mut bits = kinds
        .iter()
        .find(|(name, _)| kind.contains(name))
        .map_or(0, |(_, bit)| *bit);
    let two = kind.starts_with("Two Hand")
        || matches!(
            kind,
            "Bow" | "Crossbow" | "Quarterstaff" | "Talisman" | "Staff" | "Warstaff" | "Trap"
        );
    bits |= if two { TWO_HAND } else { ONE_HAND };
    bits |= if is_ranged_weapon(kind) {
        RANGED
    } else {
        MELEE
    };
    ModFlags::from_bits(bits)
}

fn disambiguate_weapon_range(
    flags: &mut BTreeSet<String>,
    weapon: Option<&Weapon>,
    is_attack: bool,
) {
    let Some(w) = weapon else {
        return;
    };
    if w.kind == "None" || !(flags.contains("attack") || is_attack) {
        return;
    }
    if !is_ranged_weapon(&w.kind) && flags.contains("melee") {
        flags.remove("projectile");
    } else if is_ranged_weapon(&w.kind) && flags.contains("projectile") {
        flags.remove("melee");
    }
}

pub(super) fn resolve_skill_flags(setup: &SkillSetup, weapon: Option<&Weapon>) -> BTreeSet<String> {
    let has_type = |name: &str| setup.types.contains(name);
    let mut flags = setup.skill_flags.clone();
    disambiguate_weapon_range(&mut flags, weapon, has_type("Attack"));
    flags
}

fn attack_or_cast_flags(skill_flags: &BTreeSet<String>, weapon: Option<&Weapon>) -> ModFlags {
    let has = |f: &str| skill_flags.contains(f);
    if !has("attack") && !has("nonWeaponAttack") {
        if has("thorns") {
            return ModFlags::THORNS;
        }
        return if has("spell") {
            ModFlags::CAST | ModFlags::SPELL
        } else {
            ModFlags::CAST
        };
    }
    let mut flags = ModFlags::ATTACK;
    if has("nonWeaponAttack") || has("shieldAttack") {
        return flags;
    }
    if has("unarmed") {
        return flags | ModFlags::UNARMED;
    }
    if let Some(w) = weapon {
        flags |= if w.kind == "None" {
            ModFlags::UNARMED
        } else {
            ModFlags::WEAPON | weapon_flags(&w.kind)
        };
    }
    flags
}

fn mod_flags_from_skill_flags(skill_flags: &BTreeSet<String>, weapon: Option<&Weapon>) -> ModFlags {
    let has = |f: &str| skill_flags.contains(f);
    let mut flags = attack_or_cast_flags(skill_flags, weapon);
    if has("hit") {
        flags |= ModFlags::HIT;
    }
    if has("melee") {
        flags |= ModFlags::MELEE;
        if has("attack") {
            flags |= ModFlags::MELEE_HIT;
        }
    } else if has("projectile") {
        flags |= ModFlags::PROJECTILE;
    }
    if has("area") {
        flags |= ModFlags::AREA;
    }
    flags
}

fn keyword_flags_from_skill(
    setup: &SkillSetup,
    skill_flags: &BTreeSet<String>,
    flags: ModFlags,
    weapon: Option<&Weapon>,
) -> KeywordFlags {
    let mut keywords = skill::keyword_flags_for_types(&setup.types);
    if skill_flags.contains("hit") {
        keywords |= KeywordFlags::HIT;
    }
    if weapon.is_some_and(|w| w.kind.contains("Bow")) && flags.contains(ModFlags::ATTACK) {
        keywords |= KeywordFlags::BOW;
    }
    for (flag, kw) in [
        ("arrow", KeywordFlags::ARROW),
        ("brand", KeywordFlags::BRAND),
        ("totem", KeywordFlags::TOTEM),
        ("trap", KeywordFlags::TRAP),
        ("mine", KeywordFlags::MINE),
    ] {
        if skill_flags.contains(flag) {
            keywords |= kw;
        }
    }
    keywords
}

/// Builds `EvalConfig` from `stat_set.base_flags`, `skill_types`, weapon, and hand.
pub(super) fn skill_cfg(
    env: &Env,
    skill: &SkillDef,
    setup: &SkillSetup,
    weapon: Option<&Weapon>,
    hand_cond: Option<&str>,
    slot_name: Option<String>,
) -> EvalConfig {
    let skill_flags = resolve_skill_flags(setup, weapon);
    let flags = mod_flags_from_skill_flags(&skill_flags, weapon);
    let keyword_flags = keyword_flags_from_skill(setup, &skill_flags, flags, weapon);

    let mut cfg = EvalConfig {
        flags,
        keyword_flags,
        skill_name: Some(skill.name.clone()),
        summon_skill_name: setup.summon_name.clone(),
        skill_id: Some(skill.id.clone()),
        skill_part: setup.data.get("skillPart").and_then(|v| {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "Part id."
            )]
            ((*v >= 0.0).then_some(*v as u32))
        }),
        skill_types: setup
            .types
            .iter()
            .map(|t| skill::skill_type_id(t))
            .collect(),
        slot_name: slot_name.map(|slot| {
            let base = crate::calc::items::base_weapon_slot_name(&slot);
            if base.len() == slot.len() {
                slot
            } else {
                base.to_owned()
            }
        }),
        base_flags: skill_flags,
        // `CalcActiveSkill.lua:688,702`: the effective mode uses the enemy distance.
        distance: env.mode.effective().then(|| env.enemy_distance()),
        ..EvalConfig::default()
    };
    if setup.gem_corrupted {
        cfg.conditions.insert("GemCorrupted".to_owned(), true);
    }
    if let Some(cond) = hand_cond {
        cfg.conditions.insert(cond.to_owned(), true);
    }
    cfg
}

fn uses_proxy(flags: &BTreeSet<String>) -> bool {
    ["trap", "mine", "totem"]
        .iter()
        .any(|&flag| flags.contains(flag))
}

/// Whether the user of a skill with `flags` uses it in person: it is not triggered, and not a
/// trap, a mine, or a totem. Only `skillData.triggered` counts. The `Triggered` skill type, which
/// meta supports add, does not (`CalcPerform.lua:378`). Non-minion on-death skills get the value
/// at `:1417`.
fn used_in_person(setup: &SkillSetup, flags: &BTreeSet<String>) -> bool {
    let has = |flag: &str| flags.contains(flag);
    let set = |key: &str| setup.data.get(key).is_some_and(|v| *v != 0.0);
    let triggered = set("triggered") || (set("triggeredOnDeath") && !has("minion"));
    !triggered && !uses_proxy(flags)
}

/// Sets the conditions that the use of a skill with `setup` gives its user
/// (`CalcPerform.lua:378-383`, `418`, and `445-462`).
pub(super) fn apply_use_conditions(env: &mut Env, setup: &SkillSetup, disabled: bool) {
    if !env.mode.combat() {
        return;
    }
    // A disabled skill has no flags and no skill data upstream, but it keeps its skill types
    // (`CalcActiveSkill.lua:731`).
    let flags = if disabled {
        BTreeSet::new()
    } else {
        resolve_skill_flags(setup, env.gear.weapon.as_ref())
    };
    let has = |flag: &str| flags.contains(flag);
    let uses = disabled || used_in_person(setup, &flags);
    let in_person = !uses_proxy(&flags);
    let hits = has("hit") && !has("fakeHit") && in_person;
    let totem_hits = has("totem") && has("hit");
    let used_type = |skill_type: &str| uses && setup.types.contains(skill_type);
    for (condition, met) in [
        ("AttackedRecently", uses && has("attack")),
        ("CastSpellRecently", uses && !has("attack") && has("spell")),
        ("Channelling", used_type("Channel")),
        ("UsedMovementSkillRecently", used_type("Movement")),
        (
            "UsedMinionSkillRecently",
            uses && has("minion") && has("duration"),
        ),
        ("UsedVaalSkillRecently", used_type("Vaal")),
        ("HitRecently", hits),
        ("HitSpellRecently", hits && has("spell")),
        ("HaveTotem", has("totem")),
        ("SummonedTotemRecently", has("totem")),
        ("TotemsHitRecently", totem_hits),
        ("TotemsSpellHitRecently", totem_hits && has("spell")),
    ] {
        if met {
            env.db.state.set_condition(condition, true);
        }
    }
}

/// Sets the conditions that its skill gives a minion.
pub(in crate::calc) fn apply_minion_skill_conditions(env: &mut Env, setup: &SkillSetup) {
    apply_use_conditions(env, setup, false);
    if !env.mode.combat() {
        return;
    }
    let state = &mut env.db.state;
    // Every skill of a minion is a minion skill (`CalcActiveSkill.lua:1194`).
    if setup.skill_flags.contains("duration") && used_in_person(setup, &setup.skill_flags) {
        state.set_condition("UsedMinionSkillRecently", true);
    }
}
