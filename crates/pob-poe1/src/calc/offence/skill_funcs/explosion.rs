//! On Kill Monster Explosion (`EnemyExplode` in `Data/Skills/other.lua`): its damage is a share
//! of the life of the monster (`CalcOffence.lua:1938-1951, 3840, 6197`).

use std::collections::BTreeMap;

use pob_core::mod_db::{EvalConfig, ModStore, ModType, ModValue};

use super::super::skill::MainSkill;
use super::SkillFunc;
use crate::calc::gear::weapon::DAMAGE_TYPES;
use crate::calc::modlib::{skill_data_flag, skill_data_num};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// Part of the skill that averages all sources.
const ALL_SOURCES: u32 = 3;

/// Part of the skill that ignores the chance to explode.
const IGNORE_CHANCE: u32 = 2;

/// Life of the monster that explodes, or of the corpse.
pub(in crate::calc::offence) fn monster_life(
    env: &Env<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
) -> f64 {
    skill_data_num(db, cfg, "corpseLife")
        .unwrap_or_else(|| env.constants.monster_tables.life.at_level(env.enemy_level))
}

/// One `ExplodeMod`: the damage type, the share of life in percent, and the chance.
struct Explosion {
    kind: String,
    amount: f64,
    chance: f64,
}

impl Explosion {
    fn of(value: &ModValue) -> Option<Self> {
        let ModValue::ListEntry(fields) = value else {
            return None;
        };
        let number = |key: &str| fields.get(key).and_then(ModValue::as_number);
        let ModValue::Text(kind) = fields.get("type")? else {
            return None;
        };
        Some(Self {
            kind: kind.clone(),
            amount: number("amount")?,
            chance: number("chance")?,
        })
    }

    /// Adds `share` percent of life to the types of the explosion.
    fn add_to(&self, percentages: &mut BTreeMap<String, f64>, share: f64) {
        if self.kind == "RandomElement" {
            for kind in ["Fire", "Cold", "Lightning"] {
                *percentages.entry(kind.to_owned()).or_default() += share / 3.0;
            }
        } else {
            *percentages.entry(self.kind.clone()).or_default() += share;
        }
    }
}

/// Shares of life by damage type, in percent, and the chance to explode.
type Shares = (BTreeMap<String, f64>, f64);

/// Sets `ExplodeChance` and the base damage of a monster explosion (`preDamageFunc`).
pub(super) fn apply(func: &mut SkillFunc<'_, '_>) -> bool {
    if !func.skill.has_flag("monsterExplode") {
        return false;
    }
    let explosions: Vec<_> = func
        .db
        .tabulate(Some(ModType::List), &["ExplodeMod"], func.cfg)
        .into_iter()
        .filter_map(|entry| Some((entry.source_mod.source, Explosion::of(&entry.value)?)))
        .collect();
    let (percentages, chance) = if func.part() == ALL_SOURCES {
        average_of_all(func, explosions.iter().map(|(_, explosion)| explosion))
    } else {
        let source = source_of(func.env, func.skill);
        let own = explosions.iter().filter(|(of, _)| *of == source);
        of_one_source(
            own.map(|(_, explosion)| explosion),
            func.part() == IGNORE_CHANCE,
        )
    };
    func.out
        .set("ExplodeChance", f64::min(chance * 100.0, 100.0));
    let life = monster_life(func.env, func.db, func.cfg);
    for kind in DAMAGE_TYPES {
        let base = percentages.get(kind).copied().unwrap_or(0.0) * life / 100.0;
        func.set(&format!("{kind}Min"), base);
        func.set(&format!("{kind}Max"), base);
    }
    true
}

/// The explosions of one source. The last one gives the chance.
fn of_one_source<'e>(
    explosions: impl Iterator<Item = &'e Explosion>,
    ignore_chance: bool,
) -> Shares {
    let mut percentages = BTreeMap::new();
    let mut chance = 0.0;
    for explosion in explosions {
        explosion.add_to(&mut percentages, explosion.amount);
        chance = if ignore_chance { 1.0 } else { explosion.chance };
    }
    (percentages, chance)
}

/// The average of all explosions. Armour counts a physical explosion as though it always hits.
fn average_of_all<'e>(
    func: &mut SkillFunc<'_, '_>,
    explosions: impl Iterator<Item = &'e Explosion>,
) -> Shares {
    let (shares, physical_chance) = combine(explosions);
    if physical_chance != 0.0 {
        let more = 100.0 / f64::min(physical_chance, 1.0) - 100.0;
        func.add("CalcArmourAsThoughDealing", ModType::More, more);
    }
    shares
}

/// Combines explosions, and returns the chance of a physical explosion too. Explosions of the
/// same type and amount add their chances (`typeAmountChances`).
fn combine<'e>(explosions: impl Iterator<Item = &'e Explosion>) -> (Shares, f64) {
    let mut groups: Vec<Explosion> = Vec::new();
    for explosion in explosions {
        let same = |group: &&mut Explosion| {
            group.kind == explosion.kind && group.amount.total_cmp(&explosion.amount).is_eq()
        };
        match groups.iter_mut().find(same) {
            Some(group) => group.chance += explosion.chance,
            None => groups.push(Explosion {
                kind: explosion.kind.clone(),
                ..*explosion
            }),
        }
    }
    let mut percentages = BTreeMap::new();
    let (mut chance, mut physical_chance) = (0.0, 0.0);
    for group in &groups {
        group.add_to(&mut percentages, group.amount * group.chance);
        if group.kind == "Physical" {
            physical_chance = 1.0 - (1.0 - physical_chance) * (1.0 - group.chance);
        }
        chance = 1.0 - (1.0 - chance) * (1.0 - group.chance);
    }
    ((percentages, chance), physical_chance)
}

/// Source of the explosion of the gem of `skill`: its position in the group of explosions.
fn source_of(env: &Env<'_>, skill: &MainSkill<'_>) -> Option<String> {
    env.explode_sources.get(skill.gem_index()?).cloned()
}

/// Sets `AverageHitToMonsterLifePercentage`, and the explosion chance as the hit chance.
pub(in crate::calc::offence) fn record_hit(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    (db, cfg): (&dyn ModStore, &EvalConfig),
    average_hit: f64,
    out: &mut Poe1CalcOutput,
) {
    if !skill.has_flag("monsterExplode") {
        return;
    }
    let life = monster_life(env, db, cfg);
    out.set(
        "AverageHitToMonsterLifePercentage",
        average_hit / life * 100.0,
    );
    if skill_data_flag(db, cfg, "hitChanceIsExplodeChance") {
        out.set("HitChance", out.stat("ExplodeChance"));
    }
}

/// Sets `CombinedAvgToMonsterLife`.
pub(in crate::calc::offence) fn record_combined(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    (db, cfg): (&dyn ModStore, &EvalConfig),
    out: &mut Poe1CalcOutput,
) {
    if skill.has_flag("monsterExplode") {
        let life = monster_life(env, db, cfg);
        out.set(
            "CombinedAvgToMonsterLife",
            out.stat("CombinedAvg") / life * 100.0,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{Explosion, combine};

    fn explosion(kind: &str, amount: f64, chance: f64) -> Explosion {
        Explosion {
            kind: kind.to_owned(),
            amount,
            chance,
        }
    }

    #[test]
    fn sources_of_the_same_type_and_amount_add_their_chances() {
        let tenth = explosion("Physical", 10.0, 0.1);
        let ((percentages, chance), physical) = combine([&tenth, &tenth].into_iter());
        // Upstream: ExplodeChance 20, and `CalcArmourAsThoughDealing` 400% more.
        assert!((chance - 0.2).abs() < 1e-12);
        assert!((physical - 0.2).abs() < 1e-12);
        assert!((100.0 / physical - 100.0 - 400.0).abs() < 1e-9);
        assert_eq!(percentages.get("Physical").copied(), Some(2.0));
    }

    #[test]
    fn sources_of_other_amounts_combine_their_chances() {
        let tenth = explosion("Physical", 10.0, 0.1);
        let quarter = explosion("Physical", 25.0, 0.1);
        let ((_, chance), physical) = combine([&tenth, &quarter].into_iter());
        assert!((chance - 0.19).abs() < 1e-12);
        assert!((physical - 0.19).abs() < 1e-12);
    }
}
