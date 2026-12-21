//! The rate of the skill that triggers, as the trigger counts it (`EffectiveSourceRate`).

use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType};

use super::super::tick_round;
use super::TriggerContext;
use super::engine::{RateRule, Rule, Trait};
use super::rotation::{self, Package};
use super::sources::{Candidate, Preference, Source};
use crate::calc::breakdown::calcs::triggers::source_rate::SourceRate;
use crate::calc::offense::skill_funcs::{self, SkillFunc};
use crate::calc::offense::timing::dps_multiplier;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;
use crate::calc::weapon;

/// Whether the player has a weapon in each hand.
fn dual_wields(ctx: &TriggerContext<'_, '_>) -> bool {
    ctx.env
        .item("Weapon 2")
        .and_then(|item| item.weapon.as_ref())
        .is_some_and(|weapon| weapon::type_info(&weapon.item_type).is_some())
}

/// Whether an item grants the support gem that triggers the skill.
fn is_item_support(ctx: &TriggerContext<'_, '_>) -> bool {
    ctx.skill.trigger_support().is_some_and(|support| {
        !ctx.env.data.gems.iter().any(|gem| {
            gem.granted_effect_id == support.skill.id
                || gem.secondary_granted_effect_id.as_deref() == Some(support.skill.id.as_str())
        })
    })
}

pub(super) fn is_attack(candidate: &Candidate<'_>) -> bool {
    candidate.has_type("Melee") || candidate.has_type("Attack")
}

/// Number of times per second that the other skill can trigger.
pub(super) fn source_rate(
    ctx: &TriggerContext<'_, '_>,
    rule: &mut Rule<'_>,
    (source, rate): (&Source<'_, '_>, f64),
    out: &Poe1CalcOutput,
    mut text: Option<&mut SourceRate>,
) -> f64 {
    let candidate = source.candidate;
    let mut rate = rate;
    let one_weapon = (rule.has(Trait::SourceWeapon)
        && candidate.skill.off_hand_pass(ctx.env).is_some())
        || is_item_support(ctx);
    if one_weapon
        && dual_wields(ctx)
        && is_attack(candidate)
        && !candidate.data_flag("doubleHitsWhenDualWielding")
    {
        rate /= 2.0;
        if let Some(text) = text.as_deref_mut() {
            text.dual_wield();
        }
    }
    if let Some(multiplier) = seal_multiplier(ctx.env, candidate, out) {
        rate *= multiplier;
        rule.traits.push(Trait::IgnoreTickRate);
        if let Some(text) = text.as_deref_mut() {
            text.unleash(multiplier);
        }
    }
    if rule.has(Trait::IgnoreRepeats) {
        let repeats = 1.0
            + candidate
                .db
                .sum(ModType::Base, &["RepeatCount"], &candidate.cfg);
        rate /= repeats;
        if let Some(text) = text.as_deref_mut() {
            text.repeats(repeats);
        }
    }
    match rule.limit {
        Some(RateRule::Warcry { timing, exerts }) if candidate.has_type("Melee") => warcry_rate(
            &source.out,
            (timing, exerts),
            rate,
            text,
            ctx.env.constants.misc.server_tick_rate,
        ),
        Some(RateRule::ManaSpent) if rate > 0.0 => {
            mana_spent_rate(ctx, &source.out, rate, out, text)
        }
        _ => rate,
    }
}

/// DPS multiplier of a spell with seals. `None` for other skills.
fn seal_multiplier(
    env: &Env<'_>,
    candidate: &Candidate<'_>,
    pools: &Poe1CalcOutput,
) -> Option<f64> {
    let Candidate { skill, db, cfg } = candidate;
    if !skill.has_type("CanRapidFire") || !db.flag(&["HasSeals"], &EvalConfig::default()) {
        return None;
    }
    let mut db = ModDB::with_parent(db);
    let mut out = Poe1CalcOutput::default();
    out.set("ActionSpeedMod", pools.stat("ActionSpeedMod"));
    skill_funcs::unleash(&mut SkillFunc {
        env,
        skill,
        db: &mut db,
        cfg,
        out: &mut out,
    });
    Some(dps_multiplier(&db, cfg))
}

/// Rate of the attacks that a warcry exerts.
fn warcry_rate(
    source: &Poe1CalcOutput,
    (timing, exerts): (&str, &str),
    rate: f64,
    text: Option<&mut SourceRate>,
    tick_rate: f64,
) -> f64 {
    let tick = |name: &str| tick_round(source.stat(&format!("{timing}Cry{name}")), tick_rate);
    let exerted = source.stat(&format!("{exerts}ExertsCount"));
    let duration = tick("Duration");
    let hits = (rate * duration).min(exerted).max(0.0);
    let cast_time = source.stat(&format!("{timing}CryCastTime"));
    let cooldown = tick("Cooldown");
    if let Some(text) = text {
        text.warcry((rate, duration, exerted), (hits, cast_time, cooldown));
    }
    hits / (cast_time + cooldown)
}

/// Rate at which the other skill spends the mana that Manaforged Arrows needs.
fn mana_spent_rate(
    ctx: &TriggerContext<'_, '_>,
    source: &Poe1CalcOutput,
    rate: f64,
    out: &Poe1CalcOutput,
    text: Option<&mut SourceRate>,
) -> f64 {
    let own = ctx.evaluate_untriggered(out).stat("ManaCostRaw");
    if own <= 0.0 {
        return rate;
    }
    let multiplier = ctx.data("ManaForgedArrowsPercentThreshold").unwrap_or(0.0);
    let threshold = own * multiplier;
    let cost = source.stat("ManaCostRaw");
    if let Some(text) = text {
        text.mana_spent((own, multiplier), cost);
    }
    if cost > 0.0 {
        rate / (threshold / cost).ceil()
    } else {
        0.0
    }
}

/// Rate at which hexes end or overlap, for Doom Blast.
pub(super) fn doom_blast_rate(
    ctx: &TriggerContext<'_, '_>,
    source: Option<&Source<'_, '_>>,
    rate: Option<f64>,
    text: Option<&mut SourceRate>,
) -> Option<f64> {
    let rate = rate?;
    match ctx.env.config.text("doomBlastSource") {
        Some("expiration") => {
            let source = source?;
            let duration = source.out.stat("Duration");
            if let Some(text) = text {
                let name = source.candidate.skill.skill.name.as_str();
                text.hex_expiration((name, rate), duration);
            }
            Some(rate.min(1.0 / duration))
        }
        Some("hexblast") => {
            let hexblast = |c: &Candidate<'_>| c.is_named("Hexblast");
            let found = ctx.find_source(&hexblast, Preference::Fastest, None);
            Some(found.map_or(rate, |(_, hexblast)| {
                if let Some(text) = text {
                    text.hexblast(rate, hexblast);
                }
                1.0 / (1.0 / rate + 1.0 / hexblast)
            }))
        }
        _ => Some(rate),
    }
}

/// Rate at which Vixen's Entrapment triggers the curses that replace a hex.
pub(super) fn vixen_rate(
    ctx: &TriggerContext<'_, '_>,
    rate: f64,
    out: &mut Poe1CalcOutput,
    text: Option<&mut SourceRate>,
) -> f64 {
    let wears_vixen = ctx.env.db.state.items.get("Gloves");
    if !wears_vixen.is_some_and(|item| item.name.contains("Vixen's Entrapment")) {
        out.set_flag("VixenModeNoVixenGlovesWarn", true);
    }
    let recovery = ctx.cooldown_recovery();
    let vixen = ctx.env.data.skill_by_id("SupportUniqueCastCurseOnCurse");
    let cooldown = vixen
        .and_then(|skill| skill.levels.first()?.cooldown)
        .unwrap_or(0.0)
        / recovery;
    out.set_flag("VixensTooMuchCastSpeedWarn", cooldown > 1.0 / rate);
    let effective = rotation::trigger_rate(
        &[Package::with_recovery(recovery)],
        rate,
        cooldown,
        100.0,
        ctx.env.constants.misc.server_tick_time,
    );
    if let Some(text) = text {
        text.vixen((cooldown, recovery), (effective, rate));
    }
    effective
}
