//! Hit damage of the main skill (`calcDamage` and the hit loop of `CalcOffence.lua`).

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModFlags, ModStore, ModType};

use super::conversion::ConversionTable;
use super::crit::{self, Crit};
use super::mitigation;
use super::skill::MainSkill;
use super::skill_misc;
use crate::calc::{
    modlib::{modifier, round, scale_limit_tag, skill_data_num},
    output::Poe1CalcOutput,
    setup::Env,
    weapon::DAMAGE_TYPES,
};

/// Type flags of `dmgTypeFlags` in the order of [`DAMAGE_TYPES`].
pub(super) const TYPE_FLAGS: [u8; 5] = [0x01, 0x02, 0x04, 0x08, 0x10];
const ELEMENTAL_FLAGS: u8 = 0x0E;

/// Applies modifiers that depend on the skill's rate, projectiles, or critical strikes.
pub(super) fn prepare_hit(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &mut ModDB<'_>,
    cfg: &EvalConfig,
    crit: &Crit,
    out: &mut Poe1CalcOutput,
) {
    if skill_misc::is_chaining(skill) {
        skill_misc::calc_chaining(skill, db, cfg, out);
    }
    if skill.is_projectile() {
        skill_misc::calc_projectile(env, skill, db, cfg, out);
        tornado_shot_overlap(skill, db, cfg, out);
    }
    skill_misc::apply_pacts(env, skill, db, cfg, out);
    // Skill modifiers (e.g. Arc `PerStat("ChainRemaining")`) read chain stats before hit damage.
    if out.stats.contains_key("ChainMax") {
        for stat in ["ChainMax", "Chain", "ChainRemaining"] {
            db.state.stats.insert(stat.to_owned(), out.stat(stat));
        }
    }
    crit::apply_pulse_damage(db, skill, cfg, crit);
    apply_damage_conversions(env, db, cfg);
}

fn tornado_shot_overlap(
    skill: &MainSkill<'_>,
    db: &mut ModDB<'_>,
    cfg: &EvalConfig,
    out: &Poe1CalcOutput,
) {
    if skill.skill.id != "TornadoShot" || cfg.skill_part != Some(2) {
        return;
    }
    if let Some(more) = secondary_projectile_more(db, cfg, out) {
        db.add_mod(Mod::number("DPS", ModType::More, more));
    }
}

/// `DPS` more multiplier of the Tornado Shot secondary projectiles (`act_dex.lua:16054`).
/// `None` when projectiles can return.
fn secondary_projectile_more(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &Poe1CalcOutput,
) -> Option<f64> {
    if out.stat("ReturnChance") != 0.0 {
        return None;
    }
    let secondary = db.sum(ModType::Base, &["tornadoShotSecondaryProjectiles"], cfg);
    let hit_chance = skill_data_num(db, cfg, "tornadoShotSecondaryHitChance")
        .unwrap_or(20.0 * secondary)
        .clamp(0.0, 100.0);
    let sequential = db.flag(&["SequentialProjectiles"], cfg)
        && !db.flag(
            &[
                "OneShotProj",
                "NoAdditionalProjectiles",
                "SingleProjectile",
                "TriggeredBySnipe",
            ],
            cfg,
        );
    let primary = if sequential {
        1.0
    } else {
        out.stat("ProjectileCount")
    };
    Some(hit_chance * (primary + out.stat("SplitCount")))
}

fn apply_damage_conversions(env: &Env<'_>, db: &mut ModDB<'_>, cfg: &EvalConfig) {
    let ratio = env
        .constants
        .and_then(|c| c.misc_const("Transfiguration"))
        .unwrap_or(0.3);
    let global = EvalConfig::default();
    for (name, stat, flags) in [
        ("Body", "Life", ModFlags::ATTACK),
        ("Mind", "Mana", ModFlags::default()),
        ("Soul", "EnergyShield", ModFlags::SPELL),
    ] {
        if db.flag(&[&format!("TransfigurationOf{name}")], &global) {
            let inc = (db.sum(ModType::Inc, &[stat], &global) * ratio).floor();
            db.add_mod(Mod::number("Damage", ModType::Inc, inc).with_flags(flags));
        }
    }
    if cfg.flags.contains(ModFlags::ATTACK) && db.flag(&["SpellDamageAppliesToAttacks"], cfg) {
        spell_damage_applies_to_attacks(db, cfg);
    }
    if db.flag(&["ProjectileSpeedAppliesToBowDamage"], &global) {
        for entry in db.tabulate(Some(ModType::Inc), &["ProjectileSpeed"], &global) {
            let mut modifier = entry.source_mod;
            "Damage".clone_into(&mut modifier.name);
            modifier.flags = ModFlags::BOW | ModFlags::HIT;
            db.add_mod(modifier);
        }
    }
}

/// Converts increased spell damage to attack damage (Crown of Eyes, Kinetic Bolt, Arcane Might,
/// `CalcOffence.lua:655`).
fn spell_damage_applies_to_attacks(db: &mut ModDB<'_>, cfg: &EvalConfig) {
    let ratio = db
        .max_val(&["ImprovedSpellDamageAppliesToAttacks"], cfg)
        .unwrap_or(100.0)
        / 100.0;
    let spell = EvalConfig {
        flags: ModFlags::SPELL,
        ..EvalConfig::default()
    };
    for entry in db.tabulate(Some(ModType::Inc), &["Damage"], &spell) {
        let mut modifier = entry.source_mod;
        if modifier.flags.contains(ModFlags::SPELL) {
            modifier.flags = ModFlags::from_bits(modifier.flags.bits() & !ModFlags::SPELL.bits())
                | ModFlags::ATTACK;
            if let pob_core::mod_db::ModValue::Number(value) = &mut modifier.value {
                *value *= ratio;
                for tag in &mut modifier.tags {
                    scale_limit_tag(tag, ratio);
                }
                db.add_mod(modifier);
            }
        }
    }
}

/// Spell base damage from the skill stats (`spell_minimum_base_*_damage`).
fn spell_base(skill: &MainSkill<'_>, env: &Env<'_>, kind: &str) -> (f64, f64) {
    let stats = skill.stats(env);
    let value = |prefix: &str| {
        let key = format!("{prefix}_{}_damage", kind.to_lowercase());
        stats.get(&key).copied().unwrap_or(0.0)
    };
    (value("spell_minimum_base"), value("spell_maximum_base"))
}

/// Base damage of the skill source and the added damage, for one type (`<Type>MinBase`).
pub(super) fn base_range(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    index: usize,
) -> (f64, f64) {
    let kind = DAMAGE_TYPES[index];
    let (min, max) = if skill.is_attack() {
        skill
            .weapon
            .as_ref()
            .map_or((0.0, 0.0), |w| w.damage[index])
    } else {
        spell_base(skill, env, kind)
    };
    let multiplier = skill.level.and_then(|l| l.base_multiplier).unwrap_or(1.0);
    let effectiveness = skill
        .level
        .and_then(|l| l.damage_effectiveness)
        .or(skill.skill.damage_effectiveness)
        .unwrap_or(1.0);
    let added_mult = modifier(db, cfg, &[&format!("Added{kind}Damage"), "AddedDamage"]);
    let added = |suffix: &str| {
        db.sum(ModType::Base, &[&format!("{kind}{suffix}")], cfg) * effectiveness * added_mult
    };
    (
        min * multiplier + added("Min"),
        max * multiplier + added("Max"),
    )
}

/// Everything that `calcDamage` reads.
pub(super) struct DamageCalc<'a> {
    pub(super) db: &'a dyn ModStore,
    pub(super) cfg: &'a EvalConfig,
    pub(super) table: &'a ConversionTable,
    pub(super) base: [(f64, f64); 5],
}

impl DamageCalc<'_> {
    /// Names of the damage modifiers that apply along a conversion path.
    fn mod_names(flags: u8) -> Vec<String> {
        let mut names = vec!["Damage".to_owned()];
        for (kind, flag) in DAMAGE_TYPES.iter().zip(TYPE_FLAGS) {
            if flags & flag != 0 {
                names.push(format!("{kind}Damage"));
            }
            if *kind == "Fire" && flags & ELEMENTAL_FLAGS != 0 {
                names.push("ElementalDamage".to_owned());
            }
        }
        names
    }

    /// Damage of one type, including damage converted from earlier types. Paths that are still
    /// converting stay fractional.
    pub(super) fn damage(&self, kind: usize, path: u8, converting: bool) -> (f64, f64) {
        let path = path | TYPE_FLAGS[kind];
        let (mut add_min, mut add_max) = (0.0, 0.0);
        for source in 0..kind {
            let mult = self.table.to[source][kind];
            if mult > 0.0 {
                let (min, max) = self.damage(source, path, true);
                add_min += min * mult;
                add_max += max * mult;
            }
        }
        let (base_min, base_max) = self.base[kind];
        if base_min == 0.0 && base_max == 0.0 {
            return Self::finish((add_min, add_max), converting);
        }
        let names = Self::mod_names(path);
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let (db, cfg) = (self.db, self.cfg);
        let inc = 1.0 + db.sum(ModType::Inc, &names, cfg) / 100.0;
        let more = db.more(&names, cfg);
        let name = DAMAGE_TYPES[kind];
        let side = |generic: &str, prefix: &str, base: f64, added: f64| {
            let specific = [format!("{prefix}{name}Damage")];
            let specific: Vec<&str> = specific.iter().map(String::as_str).collect();
            let inc_side = 1.0 + db.sum(ModType::Inc, &specific, cfg) / 100.0;
            (base * inc * more * db.more(&[generic], cfg) + added)
                * db.more(&specific, cfg)
                * inc_side
        };
        let min = side("MinDamage", "Min", base_min, add_min);
        let max = side("MaxDamage", "Max", base_max, add_max);
        Self::finish((min, max), converting)
    }

    fn finish((min, max): (f64, f64), converting: bool) -> (f64, f64) {
        if converting {
            (min, max)
        } else {
            (round(min), round(max))
        }
    }
}

/// Chances in percent to deal double and triple damage. Triple damage overrides double damage.
pub(super) fn double_triple(
    env: &Env<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    crit_chance: f64,
) -> (f64, f64) {
    let dd_on_crit = db
        .sum(ModType::Base, &["DoubleDamageChanceOnCrit"], cfg)
        .min(100.0);
    let dd_base = db.sum(ModType::Base, &["DoubleDamageChance"], cfg)
        + env
            .enemy_db
            .sum(ModType::Base, &["SelfDoubleDamageChance"], cfg)
        + dd_on_crit * crit_chance / 100.0;
    let td_on_crit = db
        .sum(ModType::Base, &["TripleDamageChanceOnCrit"], cfg)
        .min(100.0);
    let td = (db.sum(ModType::Base, &["TripleDamageChance"], cfg)
        + env
            .enemy_db
            .sum(ModType::Base, &["SelfTripleDamageChance"], cfg)
        + td_on_crit * crit_chance / 100.0)
        .clamp(0.0, 100.0);
    let dd = dd_base.clamp(0.0, 100.0);
    ((dd - td * dd / 100.0).max(0.0), td)
}

fn double_triple_mult(env: &Env<'_>, db: &dyn ModStore, cfg: &EvalConfig, crit_chance: f64) -> f64 {
    let (dd, td) = double_triple(env, db, cfg, crit_chance);
    1.0 + dd / 100.0 + 2.0 * td / 100.0
}

fn type_average(
    calc: &DamageCalc<'_>,
    env: &Env<'_>,
    index: usize,
    crit_mult: Option<f64>,
    hit_scale: f64,
) -> (f64, f64, f64, f64, f64, bool) {
    let kind = DAMAGE_TYPES[index];
    let (min, max) = calc.damage(index, 0, false);
    let kept = calc.table.kept[index];
    let scale = kept * crit_mult.unwrap_or(1.0) * hit_scale;
    let (raw_min, raw_max) = (min * scale, max * scale);
    let (chance, rolls, luck_rolls) = damage_rolls(calc.db, calc.cfg, kind, crit_mult.is_some());
    let not_lucky = f64::midpoint(raw_min, raw_max);
    let raw_avg = if chance >= 0.0 {
        let lucky = (raw_min + (luck_rolls - 1.0) * raw_max) / luck_rolls;
        not_lucky * (1.0 - chance) + lucky * chance
    } else {
        let unlucky = ((luck_rolls - 1.0) * raw_min + raw_max) / luck_rolls;
        let abs = chance.abs();
        not_lucky * (1.0 - abs) + unlucky * abs
    };
    if raw_avg == 0.0 {
        return (0.0, 0.0, 0.0, 0.0, rolls, min != 0.0 || max != 0.0);
    }
    let mit = mitigation::multiplier(env, calc.db, calc.cfg, kind, raw_avg);
    (
        raw_avg * mit,
        raw_avg,
        raw_min * mit,
        raw_max * mit,
        rolls,
        true,
    )
}

fn damage_rolls(db: &dyn ModStore, cfg: &EvalConfig, kind: &str, is_crit: bool) -> (f64, f64, f64) {
    let type_flag = match kind {
        "Lightning" => "LightningLuckHits",
        "Chaos" => "ChaosLuckyHits",
        "Fire" => "FireLuckyHits",
        "Cold" => "ColdLuckyHits",
        _ => "",
    };
    let ele_lucky = is_elemental_kind(kind) && db.flag(&["ElementalLuckHits"], cfg);
    let mut chance = if db.flag(&["LuckyHits"], cfg)
        || (!is_crit && kind == "Lightning" && db.flag(&["LightningNoCritLucky"], cfg))
        || (is_crit && db.flag(&["CritLucky"], cfg))
        || (!type_flag.is_empty() && db.flag(&[type_flag], cfg))
        || ele_lucky
    {
        1.0
    } else {
        db.sum(ModType::Base, &["LuckyHitsChance"], cfg).min(100.0) / 100.0
    };
    if db.flag(&["UnluckyHits"], cfg) {
        chance -= 1.0;
    }
    let (mut rolls, mut luck_rolls) = (chance, 1.0);
    if db.flag(&["ExtremeLuck"], cfg) {
        rolls *= 2.0;
        luck_rolls = 2.0;
    }
    if db.flag(&["Unexciting"], cfg) {
        rolls = 0.0;
        luck_rolls = 0.0;
    }
    (chance, rolls, luck_rolls + 2.0)
}

fn is_elemental_kind(kind: &str) -> bool {
    matches!(kind, "Fire" | "Cold" | "Lightning")
}

fn eval_hit_pass(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    base_calc: &DamageCalc<'_>,
    crit_mult: Option<f64>,
    hit_scale: f64,
    out: &mut Poe1CalcOutput,
) -> (f64, f64, f64, f64) {
    let can_hit = base_calc.cfg.flags.contains(ModFlags::HIT);
    let mut pass_cfg = base_calc.cfg.clone();
    pass_cfg
        .conditions
        .insert("CriticalStrike".to_owned(), crit_mult.is_some());
    let calc = DamageCalc {
        db: base_calc.db,
        cfg: &pass_cfg,
        table: base_calc.table,
        base: base_calc.base,
    };
    let key = if crit_mult.is_some() {
        "CritAverage"
    } else {
        "HitAverage"
    };
    let mut total = 0.0;
    let mut phys_raw = 0.0;
    let mut total_min = 0.0;
    let mut total_max = 0.0;
    for (index, kind) in DAMAGE_TYPES.iter().enumerate() {
        let blocked = !can_hit
            || base_calc
                .db
                .flag(&[&format!("DealNo{kind}"), "DealNoDamage"], &pass_cfg);
        let (average, raw_avg, min, max, rolls, can_deal) = if blocked {
            (0.0, 0.0, 0.0, 0.0, 0.0, false)
        } else {
            type_average(&calc, env, index, crit_mult, hit_scale)
        };
        if !skill.is_attack() && can_hit && can_deal {
            out.set("allMult", base_calc.table.kept[index] * hit_scale);
            out.set("DamageRolls", rolls);
            if crit_mult.is_some() {
                out.set("CritDamageRolls", rolls);
            }
        }
        out.set(&format!("{kind}{key}"), average);
        if *kind == "Physical" {
            phys_raw = raw_avg;
        }
        total += average;
        total_min += min;
        total_max += max;
    }
    (total, phys_raw, total_min, total_max)
}

/// Sets the per-type averages and returns the average hit, including critical strikes.
pub(super) fn average_hit(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    (crit, crit_mult): (f64, f64),
    out: &mut Poe1CalcOutput,
) -> f64 {
    if !cfg.flags.contains(ModFlags::HIT) {
        for kind in DAMAGE_TYPES {
            out.set(&format!("{kind}CritAverage"), 0.0);
            out.set(&format!("{kind}HitAverage"), 0.0);
        }
        out.set("impaleStoredHitAvg", 0.0);
        if !skill.is_attack() {
            out.set("TotalMin", 0.0);
            out.set("TotalMax", 0.0);
        }
        return 0.0;
    }
    let table = ConversionTable::build(db, cfg);
    let mut base = [(0.0, 0.0); 5];
    for (index, slot) in base.iter_mut().enumerate() {
        *slot = base_range(env, skill, db, cfg, index);
    }
    let hit_scale = double_triple_mult(env, db, cfg, crit);
    let base_calc = DamageCalc {
        db,
        cfg,
        table: &table,
        base,
    };
    let (crit_total, phys_raw_crit, _, _) =
        eval_hit_pass(env, skill, &base_calc, Some(crit_mult), hit_scale, out);
    let (hit_total, phys_raw_hit, hit_min, hit_max) =
        eval_hit_pass(env, skill, &base_calc, None, hit_scale, out);
    if !skill.is_attack() {
        out.set("TotalMin", hit_min);
        out.set("TotalMax", hit_max);
    }
    let chance = crit / 100.0;
    out.set(
        "impaleStoredHitAvg",
        phys_raw_crit * chance + phys_raw_hit * (1.0 - chance),
    );
    hit_total * (1.0 - chance) + crit_total * chance
}

#[cfg(test)]
mod tests {
    use pob_core::mod_db::{
        EvalConfig, Mod, ModDB, ModFlags, ModStore, ModTag, ModType, MultiplierTag,
    };

    use super::{secondary_projectile_more, spell_damage_applies_to_attacks};
    use crate::calc::output::Poe1CalcOutput;

    #[test]
    fn tornado_shot_secondary_projectiles_overlap_only_without_returning() {
        let mut db = ModDB::new();
        db.add_mod(Mod::number(
            "tornadoShotSecondaryProjectiles",
            ModType::Base,
            3.0,
        ));
        let mut out = Poe1CalcOutput::default();
        out.set("ProjectileCount", 2.0);
        out.set("SplitCount", 1.0);
        let cfg = EvalConfig::default();
        // 20% hit chance per secondary projectile, for each of 2 projectiles and 1 split.
        assert_eq!(secondary_projectile_more(&db, &cfg, &out), Some(180.0));
        out.set("ReturnChance", 50.0);
        assert_eq!(secondary_projectile_more(&db, &cfg, &out), None);
    }

    #[test]
    fn converted_spell_damage_scales_the_total_limit() {
        let mut db = ModDB::new();
        db.add_mod(Mod::flag("SpellDamageAppliesToAttacks"));
        db.add_mod(Mod::number(
            "ImprovedSpellDamageAppliesToAttacks",
            ModType::Max,
            150.0,
        ));
        // 10% per stack, up to 20% in total.
        db.add_mod(
            Mod::number("Damage", ModType::Inc, 10.0)
                .with_flags(ModFlags::SPELL)
                .with_tag(ModTag::Multiplier(MultiplierTag {
                    var: "Stack".to_owned(),
                    limit: Some(20.0),
                    limit_total: true,
                    ..MultiplierTag::default()
                })),
        );
        db.state.set_multiplier("Stack", 10.0);
        let attack = EvalConfig {
            flags: ModFlags::ATTACK,
            ..EvalConfig::default()
        };
        spell_damage_applies_to_attacks(&mut db, &attack);
        // 150% of the value and of the limit: 15% per stack, up to 30%.
        assert_eq!(db.sum(ModType::Inc, &["Damage"], &attack), 30.0);
    }
}
