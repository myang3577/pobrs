//! Damage that allies and other sources take before the player (`CalcDefence.lua:3070-3162`).

use pob_core::mod_db::{ModStore, ModType};

use super::{breakdown, cfg, sum};
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;

/// Sets the percentage of hits that an ally takes before the player, and the life of the ally.
fn ally_pool(env: &Env, out: &mut CalcOutput, name: &str, percent: f64) {
    out.set(&format!("{name}AllyDamageMitigation"), percent);
    if percent != 0.0 {
        let key = format!("Total{name}Life");
        let configured = env
            .db
            .override_val(&[&key], &cfg())
            .and_then(|value| value.as_number());
        let life = configured.unwrap_or_else(|| sum(env, &key));
        out.set(&key, life);
        if let Some(b) = out.breakdown().filter(|_| configured.is_some()) {
            breakdown::ally_life_override(b, &key, life);
        }
    }
}

/// Sets the share of hits that the companions take before the player and their life. Loyalty
/// gives its share to its companions only, so the life of the other companions counts for the
/// rest of the share (`CalcDefence.lua:3133-3160`).
fn companion_pool(env: &Env, out: &mut CalcOutput, percent: f64) {
    out.set("CompanionAllyDamageMitigation", percent);
    if percent == 0.0 {
        return;
    }
    let configured = env
        .db
        .override_val(&["TotalCompanionLife"], &cfg())
        .and_then(|value| value.as_number());
    let mut life = configured.unwrap_or_else(|| sum(env, "TotalCompanionLife"));
    let mut weight = 1.0;
    if configured.is_none() && !env.companion_lives.is_empty() {
        let mut supported = 0.0;
        for ally in &env.companion_lives {
            if let Some(redirect) = ally.loyalty_redirect {
                supported += ally.life;
                weight = 1.0 - redirect / percent;
            }
        }
        life = supported + (life - supported) * weight;
    }
    out.set("TotalCompanionLife", life);
    if let Some(b) = out.breakdown() {
        match configured {
            Some(life) => breakdown::ally_life_override(b, "TotalCompanionLife", life),
            None => breakdown::ally_life(b, "TotalCompanionLife", &env.companion_lives, weight),
        }
    }
}

/// Damage that other sources take before the player.
pub(super) fn mitigation_sources(env: &Env, out: &mut CalcOutput) {
    let frost_shield = (
        sum(env, "FrostGlobeHealth"),
        sum(env, "FrostGlobeDamageMitigation"),
    );
    out.set("FrostShieldLife", frost_shield.0);
    out.set("FrostShieldDamageMitigation", frost_shield.1);
    if let Some(b) = out.breakdown() {
        breakdown::absorb(b, "FrostShieldLife", "frost shield", frost_shield);
    }
    ally_pool(env, out, "Spectre", sum(env, "TakenFromSpectresBeforeYou"));
    let totem = sum(env, "TakenFromTotemsBeforeYou");
    ally_pool(env, out, "Totem", totem);
    out.set(
        "VaalRejuvenationTotemAllyDamageMitigation",
        sum(env, "takenFromVaalRejuvenationTotemsBeforeYou") + totem,
    );
    out.set(
        "RadianceSentinelAllyDamageMitigation",
        sum(env, "takenFromRadianceSentinelBeforeYou"),
    );
    let from_deflected = sum(env, "TakenFromCompanionBeforeYouFromDeflected");
    let from_hits = sum(env, "TakenFromCompanionBeforeYou");
    let deflect = out.number("DeflectChance").unwrap_or(0.0);
    let companion = from_hits + from_deflected * deflect / 100.0;
    companion_pool(env, out, companion);
    if let Some(b) = out
        .breakdown()
        .filter(|_| companion != 0.0 && from_deflected != 0.0)
    {
        let parts = (from_hits, from_deflected);
        breakdown::companion_mitigation(b, parts, deflect, companion);
    }
    let parent_link = sum(env, "TakenFromParentESBeforeYou");
    let party_link = sum(env, "TakenFromPartyMemberESBeforeYou");
    if parent_link == 0.0 && party_link != 0.0 {
        out.set(
            "AlliedEnergyShield",
            env.party_member
                .stat("EnergyShieldRecoveryCap")
                .unwrap_or_default(),
        );
    }
    out.set(
        "SoulLinkMitigation",
        if parent_link == 0.0 {
            party_link
        } else {
            parent_link
        },
    );
    out.set("VaalArcticArmourLife", sum(env, "VaalArcticArmourMaxHits"));
    let more = env
        .db
        .sum(ModType::More, &["VaalArcticArmourMitigation"], &cfg());
    out.set("VaalArcticArmourMitigation", (-more / 100.0).min(1.0));
}
