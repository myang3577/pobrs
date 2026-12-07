//! The minion of a summoning skill: the minion modifier store (`initMinionModDB`,
//! `addMinionModifiers`, minion buffs, charges, and Onslaught) and the offence of the minion's
//! main skill (`CalcPerform.lua:1062-1135, 1193-1268, 2028-2036, 2429-2588, 3920-3923`,
//! `CalcActiveSkill.lua:741-830`).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModFlags, ModStore, ModTag, ModType, StoreState};
use pob_data_gen::constants::GameConstantsBundle;
use pob_data_gen::game_data::MinionDef;

use super::super::ailments::AilmentSummary;
use super::super::calculate_skill;
use super::super::skill::MainSkill;
use crate::calc::buffs::enemy_ailments::SkillAilments;
use crate::calc::buffs::flasks::PendingFlaskRecoveries;
use crate::calc::buffs::gems::ally_life::{collect_minion_modifiers, minion_level};
use crate::calc::buffs::gems::minion_buffs::{MINION_AURA_EFFECT, MINION_BUFF_EFFECT};
use crate::calc::buffs::stat_map::convert_static_mods;
use crate::calc::buffs::{decode_aura_entry, merge_mods};
use crate::calc::constants::moving_enemy_bleed_damage;
use crate::calc::modlib::{self, round, scale_mod_with};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;
use crate::calc::weapon::WeaponData;

const SOURCE: &str = "Base";

/// Base values of every actor (`calcs.initModDB`, `CalcSetup.lua:34-133`) that minion offence
/// reads.
const ACTOR_BASE: [(&str, f64); 15] = [
    ("PowerChargesMax", 3.0),
    ("FrenzyChargesMax", 3.0),
    ("EnduranceChargesMax", 3.0),
    ("ChargeDuration", 10.0),
    ("ImpaleStacksMax", 5.0),
    ("BleedStacksMax", 1.0),
    ("ShockStacksMax", 1.0),
    ("ScorchStacksMax", 1.0),
    ("CritChanceCap", 100.0),
    ("MaxLifeLeechRate", 20.0),
    ("MaxManaLeechRate", 20.0),
    ("MaxEnergyShieldLeechRate", 10.0),
    ("MaxLifeLeechInstance", 10.0),
    ("MaxManaLeechInstance", 10.0),
    ("MaxEnergyShieldLeechInstance", 10.0),
];

/// Flags that a condition of the same actor enables (`calcs.initModDB`).
const ACTOR_CONDITION_FLAGS: [(&str, &str); 13] = [
    ("Onslaught", "Onslaught"),
    ("UnholyMight", "UnholyMight"),
    ("ChaoticMight", "ChaoticMight"),
    ("Fortify", "Fortify"),
    ("Fortified", "Fortified"),
    ("Tailwind", "Tailwind"),
    ("Adrenaline", "Adrenaline"),
    ("Fanaticism", "Fanaticism"),
    ("Convergence", "Convergence"),
    ("LuckyHits", "LuckyHits"),
    ("Blind", "Blinded"),
    ("Chill", "Chilled"),
    ("Freeze", "Frozen"),
];

/// Charges that a minion uses when it has the `Use<Charge>Charges` flag (`doActorCharges`).
const CHARGES: [&str; 3] = ["Power", "Frenzy", "Endurance"];

/// Total DPS and ailment summary of one minion of `summon`, or `None` when the skill summons no
/// friendly minion (`Calcs.lua:184-212` reads `minion.output`).
pub(in super::super) fn calculate(
    env: &Env<'_>,
    player_db: &dyn ModStore,
    summon: &MainSkill<'_>,
) -> Option<(f64, AilmentSummary)> {
    let minion_id = summon.skill.minion_list.first()?;
    let minion = env.data.minions.get(minion_id).filter(|m| !m.hostile)?;
    let constants = env.constants?;
    let skill_def = minion
        .skill_list
        .first()
        .and_then(|id| env.data.skill_by_id(id))?;
    let summon_db = summon.mod_db_with_parent(env, player_db);
    let cfg = summon.config();
    let level_req = summon.level.map_or(1, |l| l.level_requirement);
    let level = minion_level(env, &summon_db, &cfg, level_req, &summon.stats(env));
    let mut db = ModDB::new();
    db.state.actors.insert("parent".to_owned(), &env.db);
    db.state.actors.insert("enemy".to_owned(), &env.enemy_db);
    init_minion_db(&mut db, env, minion, level, constants);
    for m in modlib::extra_skill_mods(&summon_db, &cfg) {
        db.add_mod(m);
    }
    for m in collect_minion_modifiers(env, &summon_db, &cfg, minion_id) {
        db.add_mod(m);
    }
    apply_minion_attributes(&mut db);
    apply_minion_buffs(env, &mut db);
    apply_charges(&mut db);
    apply_onslaught(&mut db);
    let weapon = minion_weapon(env, (&summon_db, &cfg), &db, minion, level, constants);
    let skill = summon.minion_skill(env, skill_def, level, weapon);
    let minion_env = actor_env(env, db);
    let mut out = Poe1CalcOutput::default();
    out.set("ActionSpeedMod", action_speed(&minion_env.db));
    let (total_dps, summary, _) = calculate_skill(&minion_env, &minion_env.db, &skill, &mut out);
    Some((total_dps, summary))
}

fn add(db: &mut ModDB<'_>, name: &str, mod_type: ModType, value: f64, tag: Option<ModTag>) {
    let mut m = Mod::number(name, mod_type, value).with_source(SOURCE);
    m.tags.extend(tag);
    db.add_mod(m);
}

/// Base modifiers of the minion (`initMinionModDB`, `CalcPerform.lua:1193-1268`).
fn init_minion_db(
    db: &mut ModDB<'_>,
    env: &Env<'_>,
    minion: &MinionDef,
    level: u32,
    constants: &GameConstantsBundle,
) {
    db.state.set_multiplier("Level", f64::from(level));
    // Calculations run in buffed, combat, and effective mode (`CalcSetup.lua:131-133`).
    for cond in ["Buffed", "Combat", "Effective"] {
        db.state.set_condition(cond, true);
    }
    // The repeat mode applies to the skills of every actor.
    for cond in ["averageRepeat", "alwaysFinalRepeat"] {
        if env.db.state.conditions.get(cond) == Some(&true) {
            db.state.set_condition(cond, true);
        }
    }
    for (name, value) in ACTOR_BASE {
        add(db, name, ModType::Base, value, None);
    }
    for (name, var) in ACTOR_CONDITION_FLAGS {
        db.add_mod(
            Mod::flag(name)
                .with_source(SOURCE)
                .with_tag(ModTag::condition(var)),
        );
    }
    let table = |name: &str| constants.monster_stat_at_level(name, level).unwrap_or(0.0);
    let life = (table("monsterAllyLifeTable") * minion.life).floor();
    add(db, "Life", ModType::Base, life, None);
    let armour = round(table("monsterArmourTable") * minion.armour.unwrap_or(1.0));
    add(db, "Armour", ModType::Base, armour, None);
    let evasion = round(table("monsterEvasionTable") * minion.evasion.unwrap_or(1.0));
    add(db, "Evasion", ModType::Base, evasion, None);
    add_accuracy(db, env);
    add_monster_constants(db, constants);
    for (name, value) in [
        ("FireResist", minion.fire_resist),
        ("ColdResist", minion.cold_resist),
        ("LightningResist", minion.lightning_resist),
        ("ChaosResist", minion.chaos_resist),
    ] {
        add(db, name, ModType::Base, value, None);
    }
    db.add_list(&convert_static_mods(
        &minion.mod_list,
        &format!("Minion:{}", minion.name),
    ));
    let global = EvalConfig::default();
    let str_pct = env
        .db
        .sum(ModType::Base, &["StrengthAddedToMinions"], &global);
    if str_pct > 0.0 {
        let player_str = env.db.state.stats.get("Str").copied().unwrap_or(0.0);
        let strength = round(player_str * str_pct / 100.0);
        db.add_mod(Mod::number("Str", ModType::Base, strength).with_source("Player"));
    }
}

/// Minion attacks always hit unless the minion uses the player's accuracy
/// (`CalcPerform.lua:1214-1218`).
fn add_accuracy(db: &mut ModDB<'_>, env: &Env<'_>) {
    let global = EvalConfig::default();
    if env.db.flag(&["MinionAccuracyEqualsAccuracy"], &global) {
        // Upstream runs `initMinionModDB` before `doActorAttribsConditions` adds the `Dexterity`
        // base accuracy mod (`CalcPerform.lua:1215, 2016`), so exclude it before scaling.
        let base: f64 = env
            .db
            .tabulate(Some(ModType::Base), &["Accuracy"], &global)
            .iter()
            .filter(|tab| tab.source_mod.source.as_deref() != Some("Dexterity"))
            .filter_map(|tab| tab.value.as_number())
            .sum();
        let pre_attrib = if base == 0.0 {
            0.0
        } else {
            base * modlib::modifier(&env.db, &global, &["Accuracy"])
        };
        let dex = modlib::value(&env.db, &global, "Dex");
        let per_dex = env
            .db
            .override_val(&["DexAccBonusOverride"], &global)
            .and_then(|v| v.as_number())
            .unwrap_or(2.0);
        let accuracy = pre_attrib + dex * per_dex;
        db.add_mod(Mod::number("Accuracy", ModType::Base, accuracy).with_source("Player"));
    } else {
        db.add_mod(Mod::flag("CannotBeEvaded").with_source("Minion Attacks always hit"));
    }
}

/// Resolves minion Strength and adds its inherent Life and melee physical damage bonuses
/// (`doActorAttribsConditions`, `CalcPerform.lua:427-432, 531-543, 2036`).
fn apply_minion_attributes(db: &mut ModDB<'_>) {
    let global = EvalConfig::default();
    let str = round(modlib::value(db, &global, "Str")).max(0.0);
    db.state.set_stat("Str", str);
    if db.flag(
        &["NoAttributeBonuses", "NoStrengthAttributeBonuses"],
        &global,
    ) {
        return;
    }
    if !db.flag(&["NoStrBonusToLife"], &global) {
        db.add_mod(Mod::number("Life", ModType::Base, (str / 2.0).floor()).with_source("Strength"));
    }
    let melee = (str / 5.0).floor();
    db.state.set_stat("StrDmgBonus", melee);
    db.add_mod(
        Mod::number("PhysicalDamage", ModType::Inc, melee)
            .with_source("Strength")
            .with_flags(ModFlags::MELEE),
    );
}

/// Monster constant modifiers of player minions (`CalcPerform.lua:1219-1233`).
fn add_monster_constants(db: &mut ModDB<'_>, constants: &GameConstantsBundle) {
    let monster = |name: &str| {
        constants
            .monster_constants
            .get(name)
            .copied()
            .unwrap_or(0.0)
    };
    let crit_multi = monster("base_critical_strike_multiplier") - 100.0;
    add(db, "CritMultiplier", ModType::Base, crit_multi, None);
    let crit_dot = monster("critical_ailment_dot_multiplier_+");
    let on_crit = Some(ModTag::condition("CriticalStrike"));
    add(db, "DotMultiplier", ModType::Base, crit_dot, on_crit);
    let per = |var: &str| Some(ModTag::multiplier(var));
    let power_crit = monster("critical_strike_chance_+%_per_power_charge");
    add(
        db,
        "CritChance",
        ModType::Inc,
        power_crit,
        per("PowerCharge"),
    );
    for (flags, name) in [
        (ModFlags::ATTACK, "base_attack_speed_+%_per_frenzy_charge"),
        (ModFlags::CAST, "base_cast_speed_+%_per_frenzy_charge"),
    ] {
        db.add_mod(
            Mod::number("Speed", ModType::Inc, monster(name))
                .with_source(SOURCE)
                .with_flags(flags)
                .with_tag(ModTag::multiplier("FrenzyCharge")),
        );
    }
    let frenzy_more = monster("object_inherent_damage_+%_final_per_frenzy_charge");
    add(
        db,
        "Damage",
        ModType::More,
        frenzy_more,
        per("FrenzyCharge"),
    );
    for (name, key) in [
        (
            "PhysicalDamageReduction",
            "physical_damage_reduction_%_per_endurance_charge",
        ),
        (
            "ElementalDamageReduction",
            "elemental_damage_reduction_%_per_endurance_charge_if_player_minion",
        ),
    ] {
        add(
            db,
            name,
            ModType::Base,
            monster(key),
            per("EnduranceCharge"),
        );
    }
    add(db, "ProjectileCount", ModType::Base, 1.0, None);
    let fortification = monster("base_max_fortification");
    add(
        db,
        "MaximumFortification",
        ModType::Base,
        fortification,
        None,
    );
    db.add_mod(moving_enemy_bleed_damage());
}

/// Adds the player's buffs and auras that affect minions, scaled by the skill effect and the
/// minion's `BuffEffectOnSelf` (`CalcPerform.lua:2429-2437, 2576-2588`).
fn apply_minion_buffs(env: &Env<'_>, db: &mut ModDB<'_>) {
    let global = EvalConfig::default();
    let side = |names: &[&str]| {
        (
            db.sum(ModType::Inc, names, &global),
            db.more(names, &global),
        )
    };
    let aura_side = side(&MINION_AURA_EFFECT);
    let buff_side = side(&MINION_BUFF_EFFECT);
    let mut merged: BTreeMap<String, Vec<Mod>> = BTreeMap::new();
    for buff in &env.minion_buffs {
        let mut m = buff.m.clone();
        if !buff.unscalable {
            let (inc, more) = if buff.aura { aura_side } else { buff_side };
            let scale = (1.0 + (buff.inc + inc) / 100.0) * buff.more * more;
            scale_mod_with(&mut m, scale, &env.db.state);
        }
        merge_mods(&mut merged, buff.name.clone(), vec![m]);
        let name = buff.name.replace(' ', "");
        db.state.set_condition(&format!("AffectedBy{name}"), true);
        if buff.aura {
            db.state.set_condition("AffectedByAura", true);
        }
    }
    for m in merged.into_values().flatten() {
        db.add_mod(m);
    }
    // Auras of the player's modifiers reach minions too (`CalcPerform.lua:3523-3535`).
    if env.db.flag(&["SelfAurasCannotAffectAllies"], &global) {
        return;
    }
    let scale = (1.0 + aura_side.0 / 100.0) * aura_side.1;
    for value in env.db.list(&["ExtraAura"], &global) {
        if let Some((mut m, _, _)) = decode_aura_entry(&value) {
            scale_mod_with(&mut m, scale, &env.db.state);
            db.add_mod(m);
        }
    }
}

/// Charge multipliers of a minion that uses its charges (`doActorCharges`,
/// `CalcPerform.lua:1062-1135`).
fn apply_charges(db: &mut ModDB<'_>) {
    let global = EvalConfig::default();
    let mut total = 0.0;
    for charge in CHARGES {
        let max = db.sum(ModType::Base, &[&format!("{charge}ChargesMax")], &global);
        let count = if db.flag(&[&format!("Use{charge}Charges")], &global) {
            db.override_val(&[&format!("{charge}Charges")], &global)
                .and_then(|v| v.as_number())
                .unwrap_or(max)
        } else {
            0.0
        };
        total += count;
        db.state.set_multiplier(&format!("{charge}Charge"), count);
        db.state.set_multiplier(&format!("{charge}ChargeMax"), max);
        db.state
            .set_multiplier(&format!("Removable{charge}Charge"), count);
    }
    db.state.set_multiplier("TotalCharges", total);
    db.state.set_multiplier("RemovableTotalCharges", total);
}

/// Onslaught speed of the minion (`doActorMisc`, `CalcPerform.lua:717-725`).
fn apply_onslaught(db: &mut ModDB<'_>) {
    let global = EvalConfig::default();
    if !db.flag(&["Onslaught"], &global) {
        return;
    }
    let inc = db.sum(
        ModType::Inc,
        &["OnslaughtEffect", "BuffEffectOnSelf"],
        &global,
    );
    let effect = (20.0 * (1.0 + inc / 100.0)).floor();
    for flags in [ModFlags::ATTACK, ModFlags::CAST] {
        db.add_mod(
            Mod::number("Speed", ModType::Inc, effect)
                .with_source("Onslaught")
                .with_flags(flags),
        );
    }
    db.add_mod(Mod::number("MovementSpeed", ModType::Inc, effect).with_source("Onslaught"));
}

/// Action speed of the minion (`calcs.actionSpeedMod` in `CalcDefence.lua`).
fn action_speed(db: &ModDB<'_>) -> f64 {
    let global = EvalConfig::default();
    let min = db.max_val(&["MinimumActionSpeed"], &global).unwrap_or(0.0);
    (1.0 + db.sum(ModType::Inc, &["ActionSpeed"], &global) / 100.0).max(min / 100.0)
}

/// The minion's unarmed weapon from the monster damage table (`CalcActiveSkill.lua:766-830`).
fn minion_weapon(
    env: &Env<'_>,
    (summon_db, cfg): (&dyn ModStore, &EvalConfig),
    db: &ModDB<'_>,
    minion: &MinionDef,
    level: u32,
    constants: &GameConstantsBundle,
) -> WeaponData {
    let table = constants
        .monster_stat_at_level("monsterAllyDamageTable", level)
        .unwrap_or(0.0);
    let mut damage = table * minion.damage;
    if !minion.base_damage_ignores_attack_speed {
        damage *= minion.attack_time;
    }
    let mut weapon = WeaponData {
        item_type: "None".to_owned(),
        damage: [(0.0, 0.0); 5],
        attack_rate: 1.0 / minion.attack_time,
        crit_chance: 5.0,
        range: None,
        counts_as_all_1h: false,
    };
    weapon.damage[0] = (
        round(damage * (1.0 - minion.damage_spread)),
        round(damage * (1.0 + minion.damage_spread)),
    );
    let Some(parent) = env.item("Weapon 1").and_then(|item| item.weapon.as_ref()) else {
        return weapon;
    };
    if summon_db.flag(&["NonSpectreMinionsUseParentMainHandAttackTime"], cfg)
        && parent.attack_rate > 0.0
    {
        weapon.attack_rate = parent.attack_rate;
    }
    // Upstream reads the flag in the attack crit calculation (`CalcOffence.lua:3119-3124`).
    let attack = EvalConfig {
        flags: ModFlags::ATTACK,
        ..EvalConfig::default()
    };
    if db.flag(&["AttackCritIsEqualToParentMainHand"], &attack) {
        weapon.crit_chance = parent.crit_chance;
    }
    weapon
}

/// An environment where the minion is the actor: its store replaces the player store, and the
/// enemy and configuration stay the same.
fn actor_env<'e>(env: &'e Env<'_>, db: ModDB<'e>) -> Env<'e> {
    let mut enemy_db = ModDB::new();
    enemy_db.add_db(&env.enemy_db);
    let state = &env.enemy_db.state;
    enemy_db.state = StoreState {
        parent: state.parent,
        conditions: state.conditions.clone(),
        multipliers: state.multipliers.clone(),
        stats: state.stats.clone(),
        actors: state.actors.clone(),
        items: state.items.clone(),
        gem_game_ids: state.gem_game_ids.clone(),
        high_precision: state.high_precision.clone(),
    };
    Env {
        db,
        cached_db: ModDB::new(),
        enemy_db,
        config: env.config.clone(),
        enemy_level: env.enemy_level,
        enemy: env.enemy.clone(),
        class_id: env.class_id,
        gear: Vec::new(),
        doc: env.doc,
        data: env.data,
        parse_options: Rc::clone(&env.parse_options),
        guardian_item_mods: RefCell::default(),
        constants: env.constants,
        skill_ailments: SkillAilments::default(),
        flask_recoveries: PendingFlaskRecoveries::default(),
        minion_buffs: Vec::new(),
    }
}
