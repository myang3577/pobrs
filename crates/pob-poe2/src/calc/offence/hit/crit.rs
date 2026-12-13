//! Critical strikes of a hand pass (`CalcOffence.lua:3859-4029`).

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType, ModValue};

use crate::calc::items::Weapon;
use crate::calc::offence::hands::PassContext;
use crate::calc::offence::mechanics::round_to;
use crate::calc::setup::Env;

pub(in crate::calc::offence) fn crit_store(db: &dyn ModStore, uncapped: Option<f64>) -> ModDB<'_> {
    let mut hand_db = ModDB::with_parent(db);
    if let Some(uncapped) = uncapped
        && uncapped > 100.0
    {
        hand_db.add_mod(Mod::number(
            "Multiplier:ExcessHitChance",
            ModType::Base,
            round_to(uncapped - 100.0, 2),
        ));
    }
    hand_db
}

/// Base critical hit chance of a weapon. `WeaponBaseCritChance` replaces it
/// (`CalcOffence.lua:2670-2690`).
fn weapon_crit_chance(ctx: &PassContext<'_>, weapon: &Weapon) -> f64 {
    let base_chance = ctx
        .db
        .override_val(&["WeaponBaseCritChance"], &EvalConfig::default());
    match base_chance {
        Some(ModValue::Number(chance)) if weapon.kind != "None" => chance,
        _ => weapon.crit_chance,
    }
}

/// Base critical hit chance of a pass. The crit chance of the skill level replaces the weapon
/// crit chance (`CalcOffence.lua:2540-2542`).
pub(in crate::calc::offence) fn pass_base_crit(
    ctx: &PassContext<'_>,
    weapon: Option<&Weapon>,
    is_attack: bool,
) -> f64 {
    if is_attack {
        ctx.skill_crit_chance()
            .unwrap_or_else(|| weapon.map_or(0.0, |w| weapon_crit_chance(ctx, w)))
    } else {
        ctx.skill_crit_chance().unwrap_or(0.0)
    }
}

fn crit_cap(db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    match db.override_val(&["CritChanceCap"], cfg) {
        Some(ModValue::Number(n)) => n,
        _ => db.sum(ModType::Base, &["CritChanceCap"], cfg),
    }
}

/// The values of a critical hit chance from its modifiers.
#[derive(Debug, Clone, Copy)]
pub(in crate::calc) struct CritChanceParts {
    /// Base chance of the weapon or the skill (`baseCrit`).
    pub base_crit: f64,
    /// Added base chance.
    pub base: f64,
    pub inc: f64,
    pub more: f64,
    /// Chance that the enemy adds (`SelfCritChance`).
    pub enemy: f64,
    /// Chance before the cap.
    pub pre_cap: f64,
}

fn pre_effective_crit(
    env: &Env,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    base_crit: f64,
) -> (f64, Option<CritChanceParts>) {
    if db.flag(&["NeverCrit"], cfg) {
        return (0.0, None);
    }
    let crit_override = if db.flag(&["MainHandCritIsEqualToPartyMember"], cfg) {
        Some(
            env.party_member
                .stat("MainHand.CritChance")
                .unwrap_or_default(),
        )
    } else {
        db.override_val(&["CritChance"], cfg)
            .and_then(|value| value.as_number())
    };
    if crit_override.is_some_and(|n| (n - 100.0).abs() < f64::EPSILON) {
        return (100.0, None);
    }
    let base_crit = match db.override_val(&["CritChanceBase"], cfg) {
        Some(ModValue::Number(n)) => n,
        _ => crit_override.unwrap_or(base_crit),
    };
    let (base, inc, more, total) = if crit_override.is_some() {
        (0.0, 0.0, 1.0, 0.0)
    } else {
        let (enemy_base, enemy_inc, enemy_more) = if env.mode.effective() {
            let names = &["SelfCritChance"];
            (
                env.enemy_db.sum(ModType::Base, names, cfg),
                env.enemy_db.sum(ModType::Inc, names, cfg),
                env.enemy_db.more(names, cfg),
            )
        } else {
            (0.0, 0.0, 1.0)
        };
        (
            db.sum(ModType::Base, &["CritChance"], cfg),
            db.sum(ModType::Inc, &["CritChance"], cfg) + enemy_inc,
            db.more(&["CritChance"], cfg) * enemy_more,
            enemy_base,
        )
    };
    let value = round_to((base_crit + base) * (1.0 + inc / 100.0) * more + total, 2);
    let capped = value.min(crit_cap(db, cfg));
    let chance = if base_crit + base > 0.0 {
        capped.max(0.0)
    } else {
        capped
    };
    let parts = CritChanceParts {
        base_crit,
        base,
        inc,
        more,
        enemy: total,
        pre_cap: value,
    };
    (chance, Some(parts))
}

/// The more multiplier of the Critical Damage Bonus of Inevitable Critical Hits: each failed roll
/// changes the bonus of the next roll by `per_reroll` percent, until no bonus is left
/// (`CalcOffence.lua:4059-4082`).
fn inevitable_crit_more(chance: f64, pre_bifurcate: f64, bifurcate: bool, per_reroll: f64) -> f64 {
    let p = chance / 100.0;
    let q = 1.0 - p;
    let mut bonus = 0.0;
    for rerolls in 0..100_u8 {
        let roll_bonus = 1.0 + per_reroll / 100.0 * f64::from(rerolls);
        if roll_bonus <= 0.0 {
            break;
        }
        bonus += roll_bonus * q.powf(f64::from(rerolls)) * p;
    }
    if bifurcate {
        bonus *= 2.0 * pre_bifurcate / chance;
    }
    let less_pct = ((1.0 - bonus) * -100.0).round();
    (1.0 + less_pct / 100.0).max(0.0)
}

struct CritRoll {
    parts: Option<CritChanceParts>,
    pre_effective: f64,
    chance: f64,
    pre_bifurcate: f64,
    bifurcate: bool,
    inevitable: bool,
    inevitable_more: f64,
    /// `CritBifurcates` output: the average number of crit rolls of a crit.
    bifurcates: Option<f64>,
}

fn eval_crit_roll(
    env: &Env,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    base_crit: f64,
    hit: f64,
) -> CritRoll {
    let (pre_eff, parts) = pre_effective_crit(env, db, cfg, base_crit);
    let roll_confirm = parts.is_some() && env.mode.effective();
    let mut chance = if roll_confirm {
        pre_eff * hit / 100.0
    } else {
        pre_eff
    };
    if roll_confirm && db.flag(&["CritChanceLucky"], cfg) {
        chance = (1.0 - (1.0 - chance / 100.0).powi(2)) * 100.0;
    }
    let pre_bifurcate = chance;
    let bifurcate = roll_confirm && db.flag(&["BifurcateCrit"], cfg);
    if bifurcate {
        chance = (1.0 - (1.0 - chance / 100.0).powi(2)) * 100.0;
    }
    let inevitable = roll_confirm && db.flag(&["InevitableCriticalHits"], cfg) && chance > 0.0;
    let inevitable_more = if inevitable {
        inevitable_crit_more(
            chance,
            pre_bifurcate,
            bifurcate,
            env.inevitable_crit_bonus_per_reroll,
        )
    } else {
        1.0
    };
    let bifurcates = bifurcate.then(|| {
        if inevitable {
            pre_bifurcate * pre_bifurcate / chance
        } else if chance > 0.0 {
            1.0 + (pre_bifurcate * pre_bifurcate / 100.0) / chance
        } else {
            1.0
        }
    });
    if inevitable {
        chance = 100.0;
    }
    CritRoll {
        parts,
        pre_effective: pre_eff,
        chance,
        pre_bifurcate,
        bifurcate,
        inevitable,
        inevitable_more,
        bifurcates,
    }
}

fn eval_crit_multiplier(
    env: &Env,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    roll: &CritRoll,
) -> (f64, Option<f64>) {
    if db.flag(&["NeverCrit"], cfg) {
        return (0.0, None);
    }
    if db.flag(&["NoCritMultiplier"], cfg) {
        return (1.0, None);
    }
    let base = db.sum(ModType::Base, &["CritMultiplier"], cfg) / 100.0;
    let inc = 1.0 + db.sum(ModType::Inc, &["CritMultiplier"], cfg) / 100.0;
    let more = db.more(&["CritMultiplier"], cfg) * roll.inevitable_more;
    let mut extra = match db.override_val(&["CritMultiplier"], cfg) {
        Some(ModValue::Number(n)) => n / 100.0,
        _ => base * inc * more,
    };
    let pre_effective = 1.0 + extra;
    if roll.bifurcate && !roll.inevitable && roll.chance > 0.0 {
        let cond_bif = (roll.pre_bifurcate * roll.pre_bifurcate / 100.0) / roll.chance;
        extra *= 1.0 + cond_bif;
    }
    if !env.mode.effective() {
        return (1.0 + extra.max(0.0), Some(pre_effective));
    }
    let enemy_cfg = EvalConfig::default();
    extra += env
        .enemy_db
        .sum(ModType::Base, &["SelfCritMultiplier"], &enemy_cfg)
        / 100.0;
    let enemy_inc = 1.0
        + env
            .enemy_db
            .sum(ModType::Inc, &["SelfCritMultiplier"], &enemy_cfg)
            / 100.0;
    extra = round_to(extra * enemy_inc, 2);
    (1.0 + extra.max(0.0), Some(pre_effective))
}

/// Critical strike stats of one hand pass.
#[derive(Debug, Clone, Copy)]
pub(in crate::calc) struct CritStats {
    /// The values of the chance, when modifiers make it.
    pub parts: Option<CritChanceParts>,
    pub chance: f64,
    pub multiplier: f64,
    /// Crit chance before the accuracy check (`PreEffectiveCritChance`).
    pub pre_effective: f64,
    /// Crit multiplier before `BifurcateCrit` and enemy `SelfCritMultiplier`.
    pub pre_effective_multiplier: Option<f64>,
    /// Crit chance before bifurcation (`PreBifurcateCritChance`).
    pub pre_bifurcate: f64,
    /// Crit rolls per crit when the crit chance bifurcates (`CritBifurcates`).
    pub bifurcates: Option<f64>,
}

/// Evaluates the crit stats matching `CalcOffence.lua:3859-4029`.
pub(in crate::calc::offence) fn eval_crit(
    env: &Env,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    base_crit: f64,
    acc_hit_chance: f64,
) -> CritStats {
    let roll = eval_crit_roll(env, db, cfg, base_crit, acc_hit_chance);
    let (multiplier, pre_effective_multiplier) = eval_crit_multiplier(env, db, cfg, &roll);
    CritStats {
        parts: roll.parts,
        chance: roll.chance,
        multiplier,
        pre_effective: roll.pre_effective,
        pre_effective_multiplier,
        pre_bifurcate: roll.pre_bifurcate,
        bifurcates: roll.bifurcates,
    }
}
