//! Ally damage-redirection output keys and finite pool specs (`CalcDefence.lua:35-57, 2532-2600`).

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// Metadata of an external ally pool that redirects hit damage before the player
/// (`allyLifePoolList`, `CalcDefence.lua:35-45`). Order is the pool-drain order.
pub(in crate::calc) struct AllyPoolMeta {
    pub(in crate::calc) life: &'static str,
    pub(in crate::calc) mitigation: &'static str,
    redirect: Option<&'static str>,
    fallback: Option<&'static str>,
    melee_only: bool,
}

/// One finite external ally pool that redirects `percent` (0..=1) of incoming hit damage.
#[derive(Debug, Clone, Copy)]
pub(in crate::calc) struct AllyPool {
    pub(in crate::calc) life: f64,
    pub(in crate::calc) percent: f64,
}

pub(in crate::calc) const ALLY_POOLS: [AllyPoolMeta; 9] = [
    AllyPoolMeta {
        life: "TotalMinionLife",
        mitigation: "MinionAllyDamageMitigation",
        redirect: Some("takenFromMinionBeforeYou"),
        fallback: Some("Multiplier:MinionLife"),
        melee_only: false,
    },
    AllyPoolMeta {
        life: "TotalRadianceSentinelLife",
        mitigation: "RadianceSentinelAllyDamageMitigation",
        redirect: Some("takenFromRadianceSentinelBeforeYou"),
        fallback: None,
        melee_only: false,
    },
    AllyPoolMeta {
        life: "TotalSpectreLife",
        mitigation: "SpectreAllyDamageMitigation",
        redirect: Some("takenFromSpectresBeforeYou"),
        fallback: None,
        melee_only: false,
    },
    AllyPoolMeta {
        life: "TotalTotemLife",
        mitigation: "TotemAllyDamageMitigation",
        redirect: Some("takenFromTotemsBeforeYou"),
        fallback: None,
        melee_only: false,
    },
    AllyPoolMeta {
        life: "TotalVaalRejuvenationTotemLife",
        mitigation: "VaalRejuvenationTotemAllyDamageMitigation",
        redirect: Some("takenFromVaalRejuvenationTotemsBeforeYou"),
        fallback: None,
        melee_only: false,
    },
    AllyPoolMeta {
        life: "TotalVoidSpawnLife",
        mitigation: "VoidSpawnAllyDamageMitigation",
        redirect: Some("takenFromVoidSpawnBeforeYou"),
        fallback: None,
        melee_only: false,
    },
    AllyPoolMeta {
        life: "TotalStoneGolemLife",
        mitigation: "StoneGolemAllyDamageMitigation",
        redirect: Some("takenFromStoneGolemBeforeYou"),
        fallback: None,
        melee_only: true,
    },
    AllyPoolMeta {
        life: "AlliedEnergyShield",
        mitigation: "SoulLinkMitigation",
        redirect: None,
        fallback: None,
        melee_only: false,
    },
    AllyPoolMeta {
        life: "FrostShieldLife",
        mitigation: "FrostShieldDamageMitigation",
        redirect: None,
        fallback: None,
        melee_only: false,
    },
];

fn base_sum(env: &Env<'_>, cfg: &EvalConfig, name: &str) -> f64 {
    env.db.sum(ModType::Base, &[name], cfg)
}

/// Allies and effects that take damage before the player (`CalcDefence.lua:2532-2600`).
pub(in crate::calc) fn record_allies(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    let category = env.enemy.damage_type.as_str();
    let cfg = EvalConfig::default();
    for ally in &ALLY_POOLS {
        record_redirect_ally(env, &cfg, category, ally, out);
    }
    merge_shared_ally_pools(env, &cfg, out);
    out.set("FrostShieldLife", base_sum(env, &cfg, "FrostGlobeHealth"));
    out.set(
        "FrostShieldDamageMitigation",
        base_sum(env, &cfg, "FrostGlobeDamageMitigation"),
    );
    let mut soul_link = base_sum(env, &cfg, "TakenFromParentESBeforeYou");
    if soul_link == 0.0 {
        soul_link = base_sum(env, &cfg, "TakenFromPartyMemberESBeforeYou");
        if soul_link != 0.0 {
            let shield = env
                .party_member
                .stat("EnergyShieldRecoveryCap")
                .unwrap_or_default();
            out.set("AlliedEnergyShield", shield);
        }
    }
    out.set("SoulLinkMitigation", soul_link);
    out.set(
        "VaalArcticArmourLife",
        base_sum(env, &cfg, "VaalArcticArmourMaxHits"),
    );
    let arctic = env
        .db
        .sum(ModType::More, &["VaalArcticArmourMitigation"], &cfg);
    out.set("VaalArcticArmourMitigation", (-arctic / 100.0).min(1.0));
}

fn record_redirect_ally(
    env: &Env<'_>,
    cfg: &EvalConfig,
    category: &str,
    ally: &AllyPoolMeta,
    out: &mut Poe1CalcOutput,
) {
    let Some(redirect) = ally.redirect else {
        return;
    };
    let mut mitigation = base_sum(env, cfg, redirect);
    if ally.melee_only {
        mitigation = match category {
            "Melee" => mitigation,
            "Average" => mitigation / 4.0,
            _ => 0.0,
        };
    }
    out.set(ally.mitigation, mitigation);
    if mitigation == 0.0 {
        return;
    }
    let mut life = base_sum(env, cfg, ally.life);
    if life == 0.0
        && let Some(fallback) = ally.fallback
    {
        life = base_sum(env, cfg, fallback);
    }
    let final_life = env
        .db
        .override_val(&[ally.life], cfg)
        .and_then(|v| v.as_number())
        .unwrap_or(life);
    out.set(ally.life, final_life);
}

fn merge_shared_ally_pools(env: &Env<'_>, cfg: &EvalConfig, out: &mut Poe1CalcOutput) {
    for ally in &ALLY_POOLS {
        if !env
            .db
            .flag(&[&format!("MinionLifeShares{}", ally.life)], cfg)
        {
            continue;
        }
        let specific_override = env
            .db
            .override_val(&[ally.life], cfg)
            .and_then(|v| v.as_number());
        if env.db.override_val(&["TotalMinionLife"], cfg).is_none()
            && let Some(over) = specific_override
        {
            out.set("TotalMinionLife", over);
        } else if out.stat("TotalMinionLife") == 0.0
            && let Some(&life) = out.stats.get(ally.life)
        {
            out.set("TotalMinionLife", life);
        }
        let combined = out.stat("MinionAllyDamageMitigation") + out.stat(ally.mitigation);
        out.set("MinionAllyDamageMitigation", combined);
        out.set(ally.mitigation, 0.0);
        out.stats.remove(ally.life);
    }
    if out.stat("TotemAllyDamageMitigation") > 0.0
        && out.stat("TotalTotemLife") == 0.0
        && out.stat("TotalVaalRejuvenationTotemLife") > 0.0
    {
        let combined = out.stat("VaalRejuvenationTotemAllyDamageMitigation")
            + out.stat("TotemAllyDamageMitigation");
        out.set("VaalRejuvenationTotemAllyDamageMitigation", combined);
        out.set("TotemAllyDamageMitigation", 0.0);
        out.stats.remove("TotalTotemLife");
    }
}

/// Active finite ally pools in drain order (`buildAllyLifePools`, `CalcDefence.lua:47-57`).
pub(in crate::calc) fn active_ally_pools(out: &Poe1CalcOutput) -> Vec<AllyPool> {
    ALLY_POOLS
        .iter()
        .filter_map(|ally| {
            let life = out.stat(ally.life);
            let mitigation = out.stat(ally.mitigation);
            (life > 0.0 && mitigation > 0.0).then(|| AllyPool {
                life,
                percent: mitigation.min(100.0) / 100.0,
            })
        })
        .collect()
}
