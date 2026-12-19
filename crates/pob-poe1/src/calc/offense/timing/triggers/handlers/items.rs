//! Triggers of items.

use pob_core::mod_db::{EvalConfig, ModFlags, ModStore, ModType};

use super::super::TriggerContext;
use super::super::engine::{Rule, Trait};
use super::super::sources::{Candidate, granted_trigger, same_slot, slots_match};
use super::{Handler, attacks, hits, is_named};
use crate::calc::breakdown::calcs::triggers as breakdown;
use crate::mod_parser::weapons::WEAPON_1H;

/// Cooldown that an item gives the skill that it triggers with the effect of the gem, which has no
/// cooldown (`CalcTriggers.lua:975`).
const GRANTED_GEM_COOLDOWN: f64 = 1.0;

/// Trigger rate of Unseen Strike, which has no cooldown.
const UNSEEN_STRIKE_RATE: f64 = 2.0;

pub(super) fn handler<'h>(ctx: &'h TriggerContext<'_, '_>, key: &str) -> Option<Handler<'h>> {
    if key == "the hidden blade" {
        return Some(hidden_blade(ctx));
    }
    let rule = granted_skill(ctx, key)
        .or_else(|| granted_on_kill(key))
        .or_else(|| socketed_spell(ctx, key))
        .or_else(|| socketed_by_cost(ctx, key))
        .or_else(|| socketed_on_hit(ctx, key))?;
    Some(rule.into())
}

/// Unseen Strike triggers while the player has Phasing.
fn hidden_blade<'h>(ctx: &TriggerContext<'_, '_>) -> Handler<'h> {
    if !ctx.has_condition("Phasing") {
        return Handler::Disabled("This skill is requires you to be phasing");
    }
    let mut rule = Rule {
        rate_cap: Some(UNSEEN_STRIKE_RATE),
        ..Rule::global()
    };
    rule.text.rate_cap = Some(breakdown::hidden_blade(UNSEEN_STRIKE_RATE));
    rule.into()
}

/// Skills that an item grants and triggers.
fn granted_skill<'h>(ctx: &'h TriggerContext<'_, '_>, key: &str) -> Option<Rule<'h>> {
    let bow_attack = |c: &Candidate<'_>| c.has_type("Attack") && c.has_flags(ModFlags::BOW);
    let with_cooldown = |rule: Rule<'h>| Rule {
        skill_cooldown: Some(GRANTED_GEM_COOLDOWN),
        ..rule
    };
    match key {
        "law of the wilds" => Some(Rule::by_skill(|c| {
            !c.has_type("SummonsTotem") && attacks(c) && c.has_flags(ModFlags::CLAW)
        })),
        "the rippling thoughts" if is_named(ctx.skill, "Storm Cascade") => {
            Some(Rule::by_skill(attacks))
        }
        "the surging thoughts" if is_named(ctx.skill, "Storm Cascade") => {
            Some(Rule::by_skill(attacks).with(Trait::OnUse))
        }
        "replica eternity shroud" | "shroud of the lightless" => Some(Rule::global()),
        "limbsplit" | "the cauteriser" => {
            Some(Rule::by_skill(attacks).trigger_named("Gore Shockwave"))
        }
        "ngamahu's flame" => Some(Rule::by_skill(attacks).trigger_named("Molten Burst")),
        "starcaller" => Some(Rule::by_skill(attacks).trigger_named("Starfall")),
        "TriggeredMoltenStrike" => Some(Rule::by_skill(attacks)),
        "duskblight" => Some(Rule::by_skill(hits).trigger_named("Stalking Pustule")),
        "cameria's avarice" => Some(Rule::by_skill(hits).trigger_named("Icicle Burst")),
        "uul-netol's embrace" => Some(Rule::by_skill(hits).trigger_named("Bone Nova")),
        "FieryImpactHeistMaceImplicit" => Some(Rule::by_skill(attacks).with(Trait::SourceWeapon)),
        "lioneye's paws" | "replica lioneye's paws" => {
            Some(with_cooldown(Rule::by_skill(bow_attack).with(Trait::OnUse)))
        }
        "moonbender's wing" => Some(with_cooldown(
            Rule::by_skill(attacks).trigger_named("Lightning Warp"),
        )),
        "oskarm" => Some(Rule::by_skill(|c| c.has_type("Attack")).final_source_rate()),
        "ghostly artillery" => Some(
            Rule::by_skill(|c| c.has_type("Attack"))
                .with(Trait::SourceWeapon)
                .with(Trait::IgnoreRepeats)
                .with(Trait::OnUse),
        ),
        "replica gifts from above" => Some(Rule::by_skill(|c| {
            !c.has_type("SummonsTotem") && c.has_type("Attack")
        })),
        "BloodShrineUniqueTriggeredExplodingToad" => {
            let granted = granted_trigger(ctx.env, ctx.skill).and_then(|g| g.chance);
            let shrine = ctx.env.db.sum(
                ModType::Base,
                &["BloodShrineExplodingToadTriggerChance"],
                &EvalConfig::default(),
            );
            let chance = (granted.unwrap_or(0.0) + shrine).min(100.0);
            Some(Rule::by_skill(hits).chance(Some(chance)).every_hit_kills())
        }
        _ => None,
    }
}

/// Skills that an item triggers on kill. Every hit is assumed to kill.
fn granted_on_kill<'h>(key: &str) -> Option<Rule<'h>> {
    const ITEMS: [&str; 7] = [
        "rigwald's crest",
        "jorrhast's blacksteel",
        "ashcaller",
        "arakaali's fang",
        "sporeguard",
        "mark of the elder",
        "mark of the shaper",
    ];
    // Upstream shows the source rate of the first three as final.
    let position = ITEMS.iter().position(|item| *item == key)?;
    let rule = Rule::by_skill(hits).every_hit_kills();
    Some(if position < 3 {
        rule.final_source_rate()
    } else {
        rule
    })
}

/// Socketed skills that the use of another skill triggers.
fn socketed_spell<'h>(ctx: &'h TriggerContext<'_, '_>, key: &str) -> Option<Rule<'h>> {
    let unique = move |kind: &'static str| {
        move |c: &Candidate<'_>| {
            c.data_flag("triggeredByUnique") && c.has_type(kind) && same_slot(ctx.skill, &c.skill)
        }
    };
    match key {
        "poet's pen" => Some(
            Rule::by_skill(|c| hits(c) && c.has_flags(ModFlags::WAND))
                .with(Trait::OnUse)
                .shared_with(unique("Spell")),
        ),
        "asenath's chant" => Some(
            Rule::by_skill(|c| hits(c) && c.has_flags(ModFlags::BOW))
                .with(Trait::OnUse)
                .shared_with(unique("Spell")),
        ),
        "maloney's mechanism" => Some(maloney(ctx).shared_with(unique("RangedAttack"))),
        "vixen's entrapment" => Some(Rule::by_skill(|c| c.has_type("Hex")).cast_rate()),
        "flames of judgement" | "storm of judgement" => {
            let rule = Rule::by_skill(|c| c.is_named("Queen's Demand"))
                .trigger_named(&ctx.skill.skill.name)
                .final_source_rate();
            Some(rule.shared_with(|c| {
                c.data_flag("triggeredByUnique") && same_slot(ctx.skill, &c.skill)
            }))
        }
        "temporal mirage" => Some(
            Rule::by_skill(|c| c.has_type("Movement") && c.has_type("Attack"))
                .with(Trait::OnUse)
                .shared_with(|c| c.data_flag("triggeredByTemporalMirage")),
        ),
        "trigger craft" => ctx.data_flag("triggeredByCraft").then(|| {
            Rule::by_skill(|c| {
                (hits(c) || c.has_type("Spell"))
                    && !c.has_type("Aura")
                    && !c.data_flag("triggeredByCraft")
            })
            // Upstream does not read the hit chance of the skill here.
            .with(Trait::OnUse)
            .shared_with(|c| c.data_flag("triggeredByCraft") && same_slot(ctx.skill, &c.skill))
        }),
        _ => None,
    }
}

/// Maloney's Mechanism triggers when the player attacks with a Bow. The replica triggers when the
/// player casts a spell.
fn maloney<'h>(ctx: &TriggerContext<'_, '_>) -> Rule<'h> {
    let slot = ctx.cfg.slot_name.as_deref().unwrap_or_default();
    let item = ctx.env.db.state.items.get(slot);
    // The title: upstream takes the item source `Item:<id>:<title>, <base>` up to its last comma.
    let title = item.map(|item| {
        item.name
            .rsplit_once(',')
            .map_or(item.name.as_str(), |(title, _)| title)
    });
    let replica = title.is_some_and(|title| title.contains("Replica"));
    let rule = Rule::by_skill(move |c| {
        if replica {
            c.has_type("Spell")
        } else {
            c.has_type("Attack") && c.has_flags(ModFlags::BOW)
        }
    });
    let rule = Rule {
        name: title.map(str::to_owned),
        ..rule.with(Trait::OnUse)
    };
    let rule = match item {
        Some(item) => rule.trigger_named(&item.name),
        None => rule,
    };
    if replica { rule.cast_rate() } else { rule }
}

/// Socketed spells that the cost of another skill triggers.
fn socketed_by_cost<'h>(ctx: &TriggerContext<'_, '_>, key: &str) -> Option<Rule<'h>> {
    let (name, stat, chance, cost) = match key {
        "kitava's thirst" => (
            "Kitava's Thirst",
            "ManaCost",
            "KitavaTriggerChance",
            "KitavaRequiredManaCost",
        ),
        "foulborn kitava's thirst" => (
            "Foulborn Kitava's Thirst",
            "LifeCost",
            "FoulbornKitavaTriggerChance",
            "FoulbornKitavaRequiredLifeCost",
        ),
        _ => return None,
    };
    let sum = |name: &str| {
        ctx.env
            .db
            .sum(ModType::Base, &[name], &EvalConfig::default())
    };
    Some(Rule {
        name: Some(name.to_owned()),
        minimum_cost: Some((stat, sum(cost))),
        ..Rule::by_skill(|_| true)
            .with(Trait::IgnoreRepeats)
            .chance(Some(sum(chance)))
            .trigger_named(name)
    })
}

/// Socketed spells that hits or kills trigger.
fn socketed_on_hit<'h>(ctx: &'h TriggerContext<'_, '_>, key: &str) -> Option<Rule<'h>> {
    let linked = move |flag: &'static str| {
        move |c: &Candidate<'_>| c.data_flag(flag) && slots_match(ctx.skill, &c.skill)
    };
    let melee = |c: &Candidate<'_>| c.has_type("Melee");
    match key {
        "mjolner" => Some(
            Rule::by_skill(move |c| {
                hits(c)
                    && c.has_flags(ModFlags::MACE | WEAPON_1H)
                    && !slots_match(ctx.skill, &c.skill)
            })
            .shared_with(linked("triggeredByMjolner")),
        ),
        "wing of the wyvern" => Some(
            Rule::by_skill(|c| {
                hits(c) && c.has_flags(ModFlags::BOW) && !slots_match(ctx.skill, &c.skill)
            })
            .shared_with(linked("triggeredByUnique")),
        ),
        "cospri's malice" => Some(
            Rule::by_skill(move |c| {
                c.has_type("Melee") && c.has_flags(ModFlags::SWORD | WEAPON_1H)
            })
            .shared_with(|c| c.data_flag("triggeredByCospris") && same_slot(ctx.skill, &c.skill)),
        ),
        "the covetous dark" => Some(
            Rule::by_skill(melee)
                .with(Trait::IgnoreRepeats)
                .shared_with(|c| c.data_flag("triggeredByCovetousDark")),
        ),
        "seven teachings" => Some(
            Rule::by_skill(|c| {
                let unarmed_melee = ModFlags::UNARMED | ModFlags::MELEE;
                c.has_type("Melee") && c.cfg.flags.contains(unarmed_melee)
            })
            .shared_with(linked("triggeredBySevenTeachings")),
        ),
        "squirming terror" if !ctx.has_condition("KilledRecently") => {
            Some(Rule::self_cast("Squirming Terror requires recent kills"))
        }
        "squirming terror" => Some(
            Rule::by_skill(|c| c.has_type("Attack") && c.has_type("Melee"))
                .shared_with(linked("triggeredBySquirmingTerror"))
                .every_hit_kills(),
        ),
        "supporttriggerfirespellonhit" => {
            Some(Rule::by_skill(melee).shared_with(linked("triggeredBySettlersEnchantTrigger")))
        }
        "hex on trap" => Some(
            Rule::by_skill(|c| c.has_type("Trapped")).shared_with(linked("triggeredByTrapTrigger")),
        ),
        "svalinn cast on block" | "festering resentment cast on block" => {
            Some(Rule::global().shared_with(|c| {
                c.skill.trigger_support().is_some() && slots_match(ctx.skill, &c.skill)
            }))
        }
        _ => None,
    }
}
