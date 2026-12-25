//! Life, mana, and spirit reservation of persistent skills (`CalcDefence.lua:175-360`).

use std::collections::BTreeSet;

use pob_core::build_xml::{BuildDocument, GemSpec, SkillCount, SkillGroup};
use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::{GameDataBundle, SkillDef, SkillLevelDef};

use crate::calc::breakdown::calcs::defense as calcs;
use crate::calc::breakdown::calcs::defense::reservations::PoolReservation;
use crate::calc::buffs::{build_group_skill, skill_cfg};
use crate::calc::items::find_base;
use crate::calc::offense::skill_disable_reason;
use crate::calc::output::{CalcOutput, GroupSpiritReservation};
use crate::calc::setup::{Env, weapon_sets};
use crate::calc::skill::minions::{Origin, minion_kind};
use crate::calc::skill::{self, MainSkill, SkillSetup};
use crate::item::Item;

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
#[derive(Debug, Clone, Default)]
struct Reserved {
    flat: [f64; 3],
    percent: [f64; 3],
    /// Percent that skills with `HasUncancellableReservation` reserve.
    uncancelable: [f64; 3],
    /// The reservation of each pool by each skill, for the breakdowns.
    skills: Vec<[PoolReservation; 3]>,
}

impl Reserved {
    fn add(&mut self, other: Self) {
        for i in 0..POOLS.len() {
            self.flat[i] += other.flat[i];
            self.percent[i] += other.percent[i];
            self.uncancelable[i] += other.uncancelable[i];
        }
        self.skills.extend(other.skills);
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
        // Forced keys use the capitalized pool name (`ModParser.lua:5765`).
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

/// Flat and percent reservation of one pool after modifiers, with the modifiers.
fn reserve_pool(
    base: &PoolBase,
    pool: &str,
    mult: f64,
    skill_db: &ModDB<'_>,
    cfg: &EvalConfig,
) -> PoolReservation {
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
    PoolReservation {
        skill: String::new(),
        base_flat: base.flat,
        base_percent: base.percent,
        mult,
        more,
        inc,
        efficiency: eff,
        efficiency_more: eff_more,
        count: None,
        flat,
        percent,
    }
}

/// Granted effect ID of Enduring Legacy (`CalcDefence.lua:249`).
const ENDURING_LEGACY_ID: &str = "EnduringLegacyReservationPlayer";

/// Adds per-supported-skill flat reservation (Blasphemy and Enduring Legacy,
/// `CalcDefence.lua:232-264`).
fn add_supported_skill_reservation(
    bases: &mut [PoolBase; 3],
    setup: &SkillSetup,
    effect: &SkillDef,
    prefix: &str,
    group_gems: &[GemSpec],
    data: &GameDataBundle,
) {
    let instances = group_gems
        .iter()
        .filter(|gem| gem.enabled)
        .filter_map(|gem| skill::gem_skill(data, gem))
        .filter(|other| other.id != effect.id && !other.is_support)
        .filter(|other| supported_by_meta(other, &effect.id, group_gems, data))
        .count();
    let instances = u32::try_from(instances).map_or(f64::MAX, f64::from);
    for (base, pool) in bases.iter_mut().zip(POOLS) {
        let per_skill = setup
            .data
            .get(&format!("{prefix}{pool}"))
            .copied()
            .unwrap_or(0.0);
        base.flat += per_skill * instances;
    }
}

/// Applies Blasphemy and Enduring Legacy meta-skill reservations (`CalcDefence.lua:232-264`).
fn apply_meta_reservations(
    bases: &mut [PoolBase; 3],
    setup: &SkillSetup,
    effect: &SkillDef,
    group_gems: &[GemSpec],
    data: &GameDataBundle,
) {
    if effect.id != ENDURING_LEGACY_ID
        && supported_by_meta(effect, ENDURING_LEGACY_ID, group_gems, data)
    {
        bases[SPIRIT].flat = 0.0;
        bases[SPIRIT].percent = 0.0;
    }
    if setup.types.contains("IsBlasphemy") {
        add_supported_skill_reservation(
            bases,
            setup,
            effect,
            "blasphemyReservationFlat",
            group_gems,
            data,
        );
    }
    if effect.id == ENDURING_LEGACY_ID {
        add_supported_skill_reservation(
            bases,
            setup,
            effect,
            "enduringLegacyReservationFlat",
            group_gems,
            data,
        );
    }
}

/// Whether `other` is supported by the support effect of an enabled meta skill `meta_id` in
/// `group_gems`.
fn supported_by_meta(
    other: &SkillDef,
    meta_id: &str,
    group_gems: &[GemSpec],
    data: &GameDataBundle,
) -> bool {
    let mut types: BTreeSet<String> = other.skill_types.iter().cloned().collect();
    skill::link_supports(group_gems, data, other, &mut types)
        .iter()
        .any(|(support, gem)| {
            support.id != meta_id
                && skill::gem_skill(data, gem).is_some_and(|main| main.id == meta_id)
        })
}

/// Replaces the Spirit that a specter or a companion reserves with the one of its monster.
/// Returns the name of the skill with the name of the monster, as the breakdown shows it.
fn set_monster_spirit(
    spirit: &mut PoolBase,
    env: &Env,
    main: &MainSkill<'_>,
    data: &GameDataBundle,
) -> Option<String> {
    let choice = main.gem.map(|gem| &gem.minion);
    let minion = minion_kind(env, main.skill, choice, data)?;
    let def = minion.def;
    match (minion.origin, def.specter_reservation, &def.companion) {
        (Origin::Specter, Some(flat), _) => {
            spirit.flat = flat;
            Some(format!("Spectre: {}", def.name))
        }
        (Origin::Beast, _, Some(beast)) => {
            spirit.percent = beast.reservation;
            Some(format!("Companion: {}", def.name))
        }
        _ => None,
    }
}

/// Whether the item that adds `group` has a base whose granted skills reserve nothing
/// (`grantedSkillsHaveNoReservation`, `Item.lua:2995`).
fn grants_without_reservation(
    doc: &BuildDocument,
    group: &SkillGroup,
    data: &GameDataBundle,
    parser: &crate::mod_parser::ModParser,
) -> bool {
    let Some(id) = group
        .source
        .as_deref()
        .and_then(|source| source.strip_prefix("Item:"))
        .and_then(|rest| rest.split(':').next())
        .and_then(|id| id.parse::<u32>().ok())
    else {
        return false;
    };
    doc.items
        .iter()
        .find(|item| item.id == id)
        .and_then(|raw| find_base(data, &Item::from_raw_item(raw, Some(data), parser)))
        .is_some_and(|base| base.granted_skills_have_no_reservation)
}

/// Whether `main` is the skill that the item of its group grants, and the item reserves nothing
/// for it. A disabled skill keeps the reservation of its level, because upstream returns for it
/// first (`CalcActiveSkill.lua:731` and `827-832`).
fn reserves_nothing(
    env: &Env,
    main: &MainSkill<'_>,
    setup: &SkillSetup,
    (group, free_item): (&SkillGroup, bool),
) -> bool {
    let granted = main
        .gem
        .zip(group.gems.first())
        .is_some_and(|(gem, first)| std::ptr::eq(gem, first));
    free_item && granted && skill_disable_reason(main.skill, setup, env).is_none()
}

/// Reservation of one skill of `group`. `in_use` is whether the group uses the active weapon set:
/// most skills only reserve in their own set. `free_item` is whether the item that adds the group
/// reserves nothing for the skills that it grants.
fn effect_reserved(
    env: &Env,
    main: &MainSkill<'_>,
    (group, in_use, free_item): (&SkillGroup, bool, bool),
    data: &GameDataBundle,
    constants: &Poe2Constants,
) -> Reserved {
    let effect = main.skill;
    let (setup, level_bonus) = build_group_skill(env, main, data, constants);
    let mut result = Reserved::default();
    if !in_use && !weapon_sets::reserves_in_all_sets(&setup) {
        return result;
    }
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
    let level = skill::gem_level(effect, main.gem, level_bonus + setup.support_level_bonus);
    let lvl = skill::level_def(effect, level);
    let cfg = skill_cfg(effect, &setup.types);
    let mut skill_db = ModDB::with_parent(&env.db);
    skill_db.add_list(&setup.mods);
    let free = reserves_nothing(env, main, &setup, (group, free_item));
    let mut bases = pool_bases(&setup, lvl.filter(|_| !free));
    let name = set_monster_spirit(&mut bases[SPIRIT], env, main, data);
    apply_meta_reservations(&mut bases, &setup, effect, &group.gems, data);
    bases[SPIRIT].flat += skill_db.sum(ModType::Base, &["ExtraSpirit"], &cfg);
    let per_spirit = skill_db.sum(ModType::Base, &["LifeReservePercentPerSpirit"], &cfg);
    convert_pools(
        &mut bases,
        per_spirit,
        skill_db.flag(&["BloodMagicReserved"], &cfg),
    );
    let mult = (skill_db.more(&["ReservationMultiplier"], &cfg) * 10000.0).floor() / 10000.0;
    let uncancelable = skill_db.flag(&["HasUncancellableReservation"], &cfg);
    let (skills, count) = if setup.types.contains("MultipleReservation") || totem_bond {
        let free = skill_db.sum(ModType::Base, &["MinionFreeSpiritCount"], &cfg);
        // `groupCount` overrides the gem count, as in `calcs.getActiveSkillCount`.
        let skills = group
            .group_count
            .or_else(|| main.gem.map(|gem| gem.count))
            .unwrap_or(SkillCount::ONE)
            .get();
        (Some(skills), (skills - free).max(0.0))
    } else {
        (None, 1.0)
    };
    let pools = std::array::from_fn(|i| {
        let mut pool = reserve_pool(&bases[i], POOLS[i], mult, &skill_db, &cfg);
        pool.flat *= count;
        result.flat[i] = pool.flat;
        result.percent[i] = pool.percent;
        result.uncancelable[i] = if uncancelable { pool.percent } else { 0.0 };
        pool.skill.clone_from(name.as_ref().unwrap_or(&effect.name));
        pool.count = skills;
        pool
    });
    result.skills.push(pools);
    result
}

fn group_reserved(
    env: &Env,
    (group, in_use, free_item): (&SkillGroup, bool, bool),
    data: &GameDataBundle,
    constants: &Poe2Constants,
) -> Reserved {
    let mut total = Reserved::default();
    for main in skill::group_active_skills(group, data) {
        total.add(effect_reserved(
            env,
            &main,
            (group, in_use, free_item),
            data,
            constants,
        ));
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
    out.group_spirit_reservations = skill::groups_with_activity(doc, env.weapon_set)
        .enumerate()
        .map(|(group_index, (group, active))| {
            let mut entry = GroupSpiritReservation {
                group_index,
                active,
                ..GroupSpiritReservation::default()
            };
            if group.enabled {
                let skill_env = env.of_group(doc, group);
                let free_item = grants_without_reservation(doc, group, data, &env.parser);
                let reserved =
                    group_reserved(skill_env, (group, active, free_item), data, constants);
                entry.flat = reserved.flat[SPIRIT];
                entry.percent = reserved.percent[SPIRIT];
                total.add(reserved);
                entry.active = active || entry.flat + entry.percent > 0.0;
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
    if let Some(b) = out.breakdown() {
        let pools =
            std::array::from_fn(|i| (POOLS[i], total.skills.iter().map(|s| &s[i]).collect()));
        calcs::reservations::reservations(b, pools);
    }
}

/// Sets the outputs of [`calculate`] for a minion, whose skills do not reserve.
pub(super) fn calculate_minion(env: &mut Env, out: &mut CalcOutput) {
    record_reserved(env, &Reserved::default(), out);
}

fn record_reserved(env: &mut Env, total: &Reserved, out: &mut CalcOutput) {
    let cfg = EvalConfig::default();
    let threshold = env.game_constants.low_pool_threshold();
    for (i, pool) in POOLS.iter().enumerate() {
        let max = out.number(pool).unwrap_or(0.0);
        let extra = env
            .db
            .sum(ModType::Base, &[&format!("Extra{pool}Reserved")], &cfg);
        // Only life starts with its extra reservation; the other pools count it as uncancelable.
        let percent = total.percent[i] + if i == LIFE { extra } else { 0.0 };
        let reserved = total.flat[i] + (max * percent / 100.0).ceil();
        let uncancelable = extra + total.uncancelable[i];
        out.set_flag(
            &format!("{pool}HasOverride"),
            env.db.override_val(&[pool], &cfg).is_some(),
        );
        out.set(
            &format!("{pool}UncancellableReservation"),
            uncancelable.min(0.0),
        );
        out.set(
            &format!("{pool}CancellableReservation"),
            100.0 - uncancelable,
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
            // Reserving the only point of Life under Chaos Inoculation cannot grant Low Life.
            let ci_life = i == LIFE
                && out.flag("ChaosInoculation") == Some(true)
                && (max - 1.0).abs() < f64::EPSILON;
            if !ci_life && (max - reserved) / max <= if low > 0.0 { low } else { threshold } {
                env.db.state.set_condition(&format!("Low{pool}"), true);
            }
        }
    }
}
