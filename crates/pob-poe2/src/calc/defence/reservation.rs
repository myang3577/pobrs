//! Life, mana, and spirit reservation of persistent skills (`CalcDefence.lua:175-360`).

use std::collections::BTreeSet;

use pob_core::build_xml::{BuildDocument, GemSpec, SkillGroup};
use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::{GameDataBundle, SkillDef, SkillLevelDef};

use crate::calc::buffs::{build_skill_for_group, granted_effects, skill_cfg};
use crate::calc::output::{CalcOutput, GroupSpiritReservation};
use crate::calc::setup::Env;
use crate::calc::skill::minions::{Origin, minion_kind};
use crate::calc::skill::{self, SkillSetup};

/// Reservation pools. The index of a pool is the index into the arrays below.
const POOLS: [&str; 3] = ["Life", "Mana", "Spirit"];
const LIFE: usize = 0;
const MANA: usize = 1;
const SPIRIT: usize = 2;

/// Base reservation of one pool before `Reserved` and efficiency modifiers apply.
#[derive(Debug, Clone, Copy, Default)]
struct PoolBase {
    flat: f64,
    percent: f64,
    forced_flat: Option<f64>,
    forced_percent: Option<f64>,
}

/// Reservation sums of the enabled skills, per pool.
#[derive(Debug, Clone, Copy, Default)]
struct Reserved {
    flat: [f64; 3],
    percent: [f64; 3],
    /// Percent that skills with `HasUncancellableReservation` reserve.
    uncancellable: [f64; 3],
}

impl Reserved {
    fn add(&mut self, other: &Self) {
        for i in 0..POOLS.len() {
            self.flat[i] += other.flat[i];
            self.percent[i] += other.percent[i];
            self.uncancellable[i] += other.uncancellable[i];
        }
    }
}

/// Reads a base reservation from skill data, then from the gem level.
fn data_value(setup: &SkillSetup, level: Option<&SkillLevelDef>, key: &str) -> f64 {
    setup
        .data
        .get(key)
        .copied()
        .or_else(|| level.and_then(|l| l.reservation.get(key).copied()))
        .unwrap_or(0.0)
}

fn pool_bases(setup: &SkillSetup, level: Option<&SkillLevelDef>) -> [PoolBase; 3] {
    POOLS.map(|pool| {
        let lower = pool.to_lowercase();
        let key = |kind: &str| format!("{lower}Reservation{kind}");
        // Forced keys use the capitalised pool name (`ModParser.lua:5765`).
        let forced = |kind: &str| setup.data.get(&format!("{pool}Reservation{kind}Forced"));
        PoolBase {
            flat: data_value(setup, level, &key("Flat")),
            percent: data_value(setup, level, &key("Percent")),
            forced_flat: forced("Flat").copied(),
            forced_percent: forced("Percent").copied(),
        }
    })
}

/// Moves mana reservation to life for `BloodMagicReserved`, and spirit reservation to life
/// for `LifeReservePercentPerSpirit` (Atziri's Communion).
fn convert_pools(bases: &mut [PoolBase; 3], per_spirit: f64, blood_magic: bool) {
    if blood_magic {
        bases[LIFE].flat += bases[MANA].flat;
        bases[LIFE].percent += bases[MANA].percent;
        bases[LIFE].forced_flat = bases[MANA].forced_flat.take();
        bases[LIFE].forced_percent = bases[MANA].forced_percent.take();
        bases[MANA].flat = 0.0;
        bases[MANA].percent = 0.0;
    }
    if per_spirit > 0.0 {
        bases[LIFE].percent += (bases[SPIRIT].flat + bases[SPIRIT].percent) * per_spirit;
        bases[SPIRIT].flat = 0.0;
        bases[SPIRIT].percent = 0.0;
    }
}

/// Flat and percent reservation of one pool after modifiers.
fn reserve_pool(
    base: &PoolBase,
    pool: &str,
    mult: f64,
    skill_db: &ModDB<'_>,
    cfg: &EvalConfig,
) -> (f64, f64) {
    let reserved_pool = format!("{pool}Reserved");
    let eff_pool = format!("{pool}ReservationEfficiency");
    let reserved_names = [reserved_pool.as_str(), "Reserved"];
    let eff_names = [eff_pool.as_str(), "ReservationEfficiency"];
    let more = skill_db.more(&reserved_names, cfg);
    let inc = skill_db.sum(ModType::Inc, &reserved_names, cfg);
    let eff = skill_db.sum(ModType::Inc, &eff_names, cfg).max(-100.0);
    let eff_more = skill_db.more(&eff_names, cfg);
    let can_reserve = more > 0.0 && inc > -100.0 && eff > -100.0 && eff_more > 0.0;
    let scaled =
        |value: f64| (value * mult) * (100.0 + inc) / 100.0 * more / (1.0 + eff / 100.0) / eff_more;
    let flat = base.forced_flat.unwrap_or_else(|| {
        if can_reserve && base.flat * mult != 0.0 {
            scaled(base.flat).round().max(0.0)
        } else {
            0.0
        }
    });
    let percent = base.forced_percent.unwrap_or_else(|| {
        if can_reserve && base.percent * mult != 0.0 {
            ((scaled(base.percent) * 100.0).round() / 100.0).max(0.0)
        } else {
            0.0
        }
    });
    (flat, percent)
}

/// Blasphemy reserves per skill that its support effect supports (`CalcDefence.lua:232-238`).
/// The support effect needs `AppliesCurse` and excludes types such as `Trapped` and
/// `SummonsTotem` (`SupportBlasphemyPlayer`), so a group skill counts when `link_supports`
/// links the Blasphemy support to it.
fn add_blasphemy_reservation(
    bases: &mut [PoolBase; 3],
    setup: &SkillSetup,
    effect: &SkillDef,
    group_gems: &[GemSpec],
    data: &GameDataBundle,
) {
    let curses = group_gems
        .iter()
        .filter(|gem| gem.enabled)
        .filter_map(|gem| skill::gem_skill(data, gem))
        .filter(|other| other.id != effect.id && !other.is_support)
        .filter(|other| {
            let mut types: BTreeSet<String> = other.skill_types.iter().cloned().collect();
            skill::link_supports(group_gems, data, other, &mut types)
                .iter()
                .any(|(support, gem)| {
                    support.id != effect.id
                        && skill::gem_skill(data, gem).is_some_and(|main| main.id == effect.id)
                })
        })
        .count();
    let curses = u32::try_from(curses).map_or(f64::MAX, f64::from);
    for (base, pool) in bases.iter_mut().zip(POOLS) {
        let per_curse = setup
            .data
            .get(&format!("blasphemyReservationFlat{pool}"))
            .copied()
            .unwrap_or(0.0);
        base.flat += per_curse * curses;
    }
}

fn effect_reserved(
    env: &Env,
    effect: &SkillDef,
    gem: &GemSpec,
    group: &SkillGroup,
    data: &GameDataBundle,
    constants: &Poe2Constants,
) -> Reserved {
    let group_gems = group.gems.as_slice();
    let (setup, level_bonus) =
        build_skill_for_group(env, effect, gem, group_gems, data, constants, false);
    let mut result = Reserved::default();
    // Ancestral Bond makes every totem skill reserve (`CalcDefence.lua:200`).
    let totem_bond = setup.types.contains("SummonsTotem")
        && env
            .db
            .flag(&["AncestralBond"], &skill_cfg(effect, &setup.types));
    let reserves =
        setup.types.contains("HasReservation") && !setup.types.contains("ReservationBecomesCost");
    if !reserves && !totem_bond {
        return result;
    }
    let level = skill::gem_level(effect, Some(gem), level_bonus + setup.support_level_bonus);
    let lvl = skill::level_def(effect, level);
    let cfg = skill_cfg(effect, &setup.types);
    let mut skill_db = ModDB::with_parent(&env.db);
    skill_db.add_list(&setup.mods);
    let mut bases = pool_bases(&setup, lvl);
    if let Some(minion) = minion_kind(env, effect, Some(&gem.minion), data) {
        match minion.origin {
            Origin::Summoned => {}
            Origin::Spectre => bases[SPIRIT].flat = minion.def.spectre_reservation.unwrap_or(0.0),
            Origin::Beast => {
                bases[SPIRIT].percent = minion.def.companion.map_or(0.0, |beast| beast.reservation);
            }
        }
    }
    if setup.types.contains("IsBlasphemy") {
        add_blasphemy_reservation(&mut bases, &setup, effect, group_gems, data);
    }
    bases[SPIRIT].flat += skill_db.sum(ModType::Base, &["ExtraSpirit"], &cfg);
    let per_spirit = skill_db.sum(ModType::Base, &["LifeReservePercentPerSpirit"], &cfg);
    convert_pools(
        &mut bases,
        per_spirit,
        skill_db.flag(&["BloodMagicReserved"], &cfg),
    );
    let mult = (skill_db.more(&["ReservationMultiplier"], &cfg) * 10000.0).floor() / 10000.0;
    let uncancellable = skill_db.flag(&["HasUncancellableReservation"], &cfg);
    let count = if setup.types.contains("MultipleReservation") || totem_bond {
        let free = skill_db.sum(ModType::Base, &["MinionFreeSpiritCount"], &cfg);
        // `groupCount` overrides the gem count, as in `calcs.getActiveSkillCount`.
        let skills = f64::from(group.group_count.unwrap_or_else(|| gem.count.max(1)));
        (skills - free).max(0.0)
    } else {
        1.0
    };
    for (i, pool) in POOLS.iter().enumerate() {
        let (flat, percent) = reserve_pool(&bases[i], pool, mult, &skill_db, &cfg);
        result.flat[i] = flat * count;
        result.percent[i] = percent;
        result.uncancellable[i] = if uncancellable { percent } else { 0.0 };
    }
    result
}

fn group_reserved(
    env: &Env,
    group: &SkillGroup,
    data: &GameDataBundle,
    constants: &Poe2Constants,
) -> Reserved {
    let mut total = Reserved::default();
    for gem in group.gems.iter().filter(|g| g.enabled) {
        for (effect, enabled) in granted_effects(data, gem) {
            if enabled && !effect.is_support {
                total.add(&effect_reserved(env, effect, gem, group, data, constants));
            }
        }
    }
    total
}

fn reserve_groups(
    env: &Env,
    doc: &BuildDocument,
    data: &GameDataBundle,
    constants: &Poe2Constants,
    out: &mut CalcOutput,
) -> Reserved {
    let mut total = Reserved::default();
    out.group_spirit_reservations = skill::groups_with_activity(doc)
        .enumerate()
        .map(|(group_index, (group, active))| {
            let mut entry = GroupSpiritReservation {
                group_index,
                active,
                ..GroupSpiritReservation::default()
            };
            if active {
                let reserved = group_reserved(env, group, data, constants);
                total.add(&reserved);
                entry.flat = reserved.flat[SPIRIT];
                entry.percent = reserved.percent[SPIRIT];
            }
            entry
        })
        .collect();
    total
}

/// Sets `Life`, `Mana`, and `Spirit` reserved and unreserved outputs, and the `Low<Pool>`
/// conditions (`doActorLifeManaSpiritReservation`, `CalcDefence.lua:347-350`).
pub(in crate::calc) fn calculate(
    env: &mut Env,
    doc: &BuildDocument,
    data: &GameDataBundle,
    constants: &Poe2Constants,
    out: &mut CalcOutput,
) {
    let total = reserve_groups(env, doc, data, constants, out);
    record_reserved(env, &total, out);
}

/// Sets the outputs of [`calculate`] for a minion, whose skills do not reserve.
pub(super) fn calculate_minion(env: &mut Env, out: &mut CalcOutput) {
    record_reserved(env, &Reserved::default(), out);
}

fn record_reserved(env: &mut Env, total: &Reserved, out: &mut CalcOutput) {
    let cfg = EvalConfig::default();
    let threshold = env.misc.low_pool_threshold;
    for (i, pool) in POOLS.iter().enumerate() {
        let max = out.number(pool).unwrap_or(0.0);
        let extra = env
            .db
            .sum(ModType::Base, &[&format!("Extra{pool}Reserved")], &cfg);
        // Only life starts with its extra reservation; the other pools count it as uncancellable.
        let percent = total.percent[i] + if i == LIFE { extra } else { 0.0 };
        let reserved = total.flat[i] + (max * percent / 100.0).ceil();
        let uncancellable = extra + total.uncancellable[i];
        out.set_flag(
            &format!("{pool}HasOverride"),
            env.db.override_val(&[pool], &cfg).is_some(),
        );
        out.set(
            &format!("{pool}UncancellableReservation"),
            uncancellable.min(0.0),
        );
        out.set(
            &format!("{pool}CancellableReservation"),
            100.0 - uncancellable,
        );
        out.set(&format!("{pool}Reserved"), reserved.min(max));
        out.set(&format!("{pool}Unreserved"), max - reserved);
        if max > 0.0 {
            out.set(
                &format!("{pool}ReservedPercent"),
                (reserved / max * 100.0).min(100.0),
            );
            out.set(
                &format!("{pool}UnreservedPercent"),
                (max - reserved) / max * 100.0,
            );
            let low = env
                .db
                .sum(ModType::Base, &[&format!("Low{pool}Percentage")], &cfg);
            if (max - reserved) / max <= if low > 0.0 { low } else { threshold } {
                env.db.state.set_condition(&format!("Low{pool}"), true);
            }
        }
    }
}
