//! Life of the minions that take damage before the player (`CalcPerform.lua:1278-1295` and
//! `3779-3870`).

use std::collections::BTreeSet;

use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModType};

use super::super::MainSkill;
use super::Minion;
use crate::calc::breakdown::calcs::defence::ehp::{self, AllyEntry};
use crate::calc::buffs::gems;
use crate::calc::modlib;
use crate::calc::offence::skill_misc::enabled_skills;
use crate::calc::offence::timing::totems;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// Defensive ally life pool backed by a summoned minion (`CalcPerform.lua:1279-1285`).
#[derive(Clone, Copy)]
struct AllyPoolDef {
    life: &'static str,
    redirect: &'static str,
    source: &'static str,
    limit: Option<&'static str>,
}

const COMPANIONSHIP_POOL: AllyPoolDef = AllyPoolDef {
    life: "TotalMinionLife",
    redirect: "takenFromMinionBeforeYou",
    source: "Minion",
    limit: None,
};

const ALLY_REDIRECTS: [&str; 7] = [
    "takenFromMinionBeforeYou",
    "takenFromRadianceSentinelBeforeYou",
    "takenFromSpectresBeforeYou",
    "takenFromTotemsBeforeYou",
    "takenFromVaalRejuvenationTotemsBeforeYou",
    "takenFromVoidSpawnBeforeYou",
    "takenFromStoneGolemBeforeYou",
];

fn skill_life_pool(skill_name: &str) -> Option<AllyPoolDef> {
    match skill_name {
        "Summon Sentinel of Radiance" => Some(AllyPoolDef {
            life: "TotalRadianceSentinelLife",
            redirect: "takenFromRadianceSentinelBeforeYou",
            source: "Sentinel of Radiance",
            limit: None,
        }),
        "Summon Void Spawn" => Some(AllyPoolDef {
            life: "TotalVoidSpawnLife",
            redirect: "takenFromVoidSpawnBeforeYou",
            source: "Void Spawns",
            limit: Some("ActiveVoidSpawnLimit"),
        }),
        "Summon Stone Golem of Safeguarding" => Some(AllyPoolDef {
            life: "TotalStoneGolemLife",
            redirect: "takenFromStoneGolemBeforeYou",
            source: "Stone Golem",
            limit: None,
        }),
        _ => None,
    }
}

const SPECTRE_POOL: AllyPoolDef = AllyPoolDef {
    life: "TotalSpectreLife",
    redirect: "takenFromSpectresBeforeYou",
    source: "Spectres",
    limit: None,
};

const TOTEM_POOL: AllyPoolDef = AllyPoolDef {
    life: "TotalTotemLife",
    redirect: "takenFromTotemsBeforeYou",
    source: "Totem",
    limit: None,
};

const VAAL_TOTEM_POOL: AllyPoolDef = AllyPoolDef {
    life: "TotalVaalRejuvenationTotemLife",
    redirect: "takenFromVaalRejuvenationTotemsBeforeYou",
    source: "Vaal Rejuvenation Totem",
    limit: None,
};

/// Skill type of the skills whose minions take no damage.
const UNDAMAGEABLE: &str = "MinionsAreUndamagable";

fn base_sum(env: &Env<'_>, name: &str) -> f64 {
    env.db.sum(ModType::Base, &[name], &EvalConfig::default())
}

/// Whether a support of `summon` is Companionship, which redirects damage to its minion.
fn has_companionship(env: &Env<'_>, summon: &MainSkill<'_>) -> bool {
    summon.supports.iter().any(|support| {
        let stats = gems::level_stats(support, env.constants);
        gems::stat_map_entries(support.skill, &stats, env.constants, "")
            .iter()
            .any(|(m, _)| m.name == COMPANIONSHIP_POOL.redirect)
    })
}

/// The pools of the minion that `summon` summons. The second value is the name of the pool that
/// shares its life with Companionship: both redirects spend the life of the same minion.
fn pools_of(env: &Env<'_>, summon: &MainSkill<'_>) -> (Vec<AllyPoolDef>, Option<&'static str>) {
    let own = if summon.has_flag("spectre") {
        Some(SPECTRE_POOL)
    } else {
        skill_life_pool(&summon.skill.name)
    };
    let mut pools: Vec<AllyPoolDef> = own.into_iter().collect();
    if !has_companionship(env, summon) {
        return (pools, None);
    }
    let redirects = |pool: AllyPoolDef| base_sum(env, pool.redirect) != 0.0;
    if let Some(own) = own.filter(|own| redirects(*own) && redirects(COMPANIONSHIP_POOL)) {
        return (vec![COMPANIONSHIP_POOL], Some(own.life));
    }
    pools.push(COMPANIONSHIP_POOL);
    (pools, None)
}

/// Adds the life of the minions that take damage before the player.
pub(in crate::calc) fn add_ally_life(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    let redirects = ALLY_REDIRECTS.iter().any(|name| base_sum(env, name) != 0.0);
    if !redirects {
        return;
    }
    let (mods, entries) = AllyLife::collect(env, out);
    env.db.add_list(&mods);
    if let Some(b) = out.breakdown() {
        ehp::ally_life(b, &entries);
    }
}

struct AllyLife<'a, 'e> {
    env: &'a Env<'e>,
    out: &'a Poe1CalcOutput,
    /// Pools that have their life.
    filled: BTreeSet<&'static str>,
    /// Life of the first spectre.
    first_spectre: Option<f64>,
    spectres: f64,
    mods: Vec<Mod>,
    /// The minions and totems of each pool (`allyLifeList`).
    entries: Vec<AllyEntry>,
    /// The entry of the first spectre.
    spectre_entry: Option<usize>,
}

impl<'a> AllyLife<'a, 'a> {
    fn collect(env: &'a Env<'a>, out: &'a Poe1CalcOutput) -> (Vec<Mod>, Vec<AllyEntry>) {
        let mut pools = Self {
            env,
            out,
            filled: BTreeSet::new(),
            first_spectre: None,
            spectres: 0.0,
            mods: Vec::new(),
            entries: Vec::new(),
            spectre_entry: None,
        };
        // The player gives buffs to minions only when the main skill summons one.
        let main = MainSkill::resolve(env);
        let has_buffs = main.is_some_and(|main| main.summons_minions(env));
        for (summon, _) in enabled_skills(env) {
            if !summon.has_type(UNDAMAGEABLE) {
                pools.add_skill(&summon, has_buffs);
            }
        }
        pools.fill_spectres();
        pools.add_totems();
        (pools.mods, pools.entries)
    }

    fn spectre_limit(&self) -> f64 {
        let configured = self.env.config.input_number("multiplierSummonedMinion");
        let limit = self.out.stat("ActiveSpectreLimit");
        configured
            .filter(|count| *count != 0.0)
            .map_or(limit, |count| limit.min(count))
    }

    fn add_skill(&mut self, summon: &MainSkill<'a>, has_buffs: bool) {
        let (pools, shared) = pools_of(self.env, summon);
        if pools.is_empty() {
            return;
        }
        let Some(mut minion) = Minion::new(self.env, &self.env.db, summon) else {
            return;
        };
        if has_buffs {
            minion.apply_buffs(self.env);
        }
        if let Some(life) = shared {
            let name = format!("MinionLifeShares{life}");
            self.mods
                .push(Mod::flag(&name).with_source("Companionship"));
        }
        let global = EvalConfig::default();
        for pool in pools {
            let is_spectre = pool.life == SPECTRE_POOL.life;
            let is_full = if is_spectre {
                self.spectres >= self.spectre_limit()
            } else {
                self.filled.contains(pool.life)
            };
            if is_full
                || base_sum(self.env, pool.redirect) == 0.0
                || self.env.db.override_val(&[pool.life], &global).is_some()
            {
                continue;
            }
            let life = minion.life();
            if is_spectre {
                self.spectres += 1.0;
                self.first_spectre.get_or_insert(life);
            } else {
                self.filled.insert(pool.life);
            }
            let count = pool
                .limit
                .map_or(1.0, |limit| self.limit_count(summon, limit));
            self.add_life(pool, life * count);
            self.add_entry(pool, &minion.kind.def.name, (life * count, count));
        }
    }

    /// Adds the minions of `name` to the allies of `pool`: their life and count.
    fn add_entry(&mut self, pool: AllyPoolDef, name: &str, (life, count): (f64, f64)) {
        if pool.life == SPECTRE_POOL.life && self.spectre_entry.is_none() {
            self.spectre_entry = Some(self.entries.len());
        }
        self.entries.push(AllyEntry {
            pool: pool.life,
            name: name.to_owned(),
            life,
            count,
        });
    }

    fn limit_count(&self, summon: &MainSkill<'_>, limit: &str) -> f64 {
        self.out
            .stats
            .get(limit)
            .copied()
            .unwrap_or_else(|| modlib::value(&summon.mod_db(self.env), &summon.config(), limit))
    }

    fn add_life(&mut self, pool: AllyPoolDef, life: f64) {
        let m = Mod::number(pool.life, ModType::Base, life);
        self.mods.push(m.with_source(pool.source));
    }

    /// Adds the life of the nearest totem, which is the totem with the most life.
    fn add_totems(&mut self) {
        let (mut normal, mut vaal) = (None::<(f64, &str)>, None::<(f64, &str)>);
        for (skill, _) in enabled_skills(self.env) {
            if !skill.has_flag("totem") {
                continue;
            }
            let life = totems::life(self.env, &skill, &skill.mod_db(self.env), &skill.config());
            let nearest = if skill.skill.name == "Vaal Rejuvenation Totem" {
                &mut vaal
            } else {
                &mut normal
            };
            if nearest.is_none_or(|(other, _)| life > other) {
                *nearest = Some((life, &skill.skill.name));
            }
        }
        let global = EvalConfig::default();
        let is_fixed = |pool: &AllyPoolDef| {
            let name = [pool.life];
            self.env.db.override_val(&name, &global).is_some()
        };
        let fixed = is_fixed(&TOTEM_POOL);
        let redirects = base_sum(self.env, TOTEM_POOL.redirect) != 0.0;
        let vaal_is_nearest =
            vaal.is_some_and(|(life, _)| normal.is_none_or(|(other, _)| life > other));
        let vaal_redirects = base_sum(self.env, VAAL_TOTEM_POOL.redirect) != 0.0
            || (vaal_is_nearest && redirects && !fixed);
        let vaal = vaal.filter(|_| vaal_redirects && !is_fixed(&VAAL_TOTEM_POOL));
        let normal = normal.filter(|_| redirects && !fixed && !vaal_is_nearest);
        if let Some((life, name)) = normal {
            self.add_life(TOTEM_POOL, life);
            self.entries
                .push(AllyEntry::single(TOTEM_POOL.life, name, life));
        }
        if let Some((life, name)) = vaal {
            self.add_life(VAAL_TOTEM_POOL, life);
            self.entries
                .push(AllyEntry::single(VAAL_TOTEM_POOL.life, name, life));
        }
    }

    /// Each skill that raises spectres is one spectre. The first one fills the other places.
    fn fill_spectres(&mut self) {
        let free = self.spectre_limit() - self.spectres;
        if let Some(life) = self.first_spectre.filter(|_| free > 0.0) {
            self.add_life(SPECTRE_POOL, life * free);
            if let Some(entry) = self
                .spectre_entry
                .and_then(|index| self.entries.get_mut(index))
            {
                entry.count += free;
                entry.life += life * free;
            }
        }
    }
}
