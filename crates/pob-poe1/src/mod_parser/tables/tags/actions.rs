//! Phrases that depend on what the player did recently.

use crate::mod_parser::part::part;
use crate::mod_parser::tag::{TagFields, cond, mult, mult_at_least, not_cond};

use crate::mod_parser::parse::PartEntry;

pub(in crate::mod_parser) static ACTIONS: &[PartEntry] = &[
    ("if you[' ]h?a?ve consumed a corpse recently", |_| {
        part().tag(cond("ConsumedCorpseRecently"))
    }),
    ("if you[' ]h?a?ve cursed an enemy recently", |_| {
        part().tag(cond("CursedEnemyRecently"))
    }),
    ("if you[' ]h?a?ve cast a mark spell recently", |_| {
        part().tag(cond("CastMarkRecently"))
    }),
    ("if you have ?n[o']t consumed a corpse recently", |_| {
        part().tag(not_cond("ConsumedCorpseRecently"))
    }),
    ("for each corpse consumed recently", |_| {
        part().tag(mult("CorpseConsumedRecently"))
    }),
    ("if you[' ]h?a?ve taunted an enemy recently", |_| {
        part().tag(cond("TauntedEnemyRecently"))
    }),
    ("if you[' ]h?a?ve used a skill recently", |_| {
        part().tag(cond("UsedSkillRecently"))
    }),
    ("if you[' ]h?a?ve used a travel skill recently", |_| {
        part().tag(cond("UsedTravelSkillRecently"))
    }),
    ("for each skill you've used recently, up to (%d+)%%", |c| {
        part().tag(mult("SkillUsedRecently").limit(c.num(1)).limit_total())
    }),
    (
        "for each different non%-instant spell you[' ]h?a?ve cast recently",
        |_| part().tag(mult("NonInstantSpellCastRecently")),
    ),
    ("if you[' ]h?a?ve used a warcry recently", |_| {
        part().tag(cond("UsedWarcryRecently"))
    }),
    ("if you[' ]h?a?ve warcried recently", |_| {
        part().tag(cond("UsedWarcryRecently"))
    }),
    ("if you[' ]h?a?ve not warcried recently", |_| {
        part().tag(not_cond("UsedWarcryRecently"))
    }),
    ("for each time you[' ]h?a?ve warcried recently", |_| {
        part().tag(mult("WarcryUsedRecently"))
    }),
    ("for each warcry exerting them", |_| {
        part().tag(mult("ExertingWarcryCount"))
    }),
    ("when you warcry", |_| {
        part().tag(cond("UsedWarcryRecently"))
    }),
    ("if you[' ]h?a?ve warcried in the past 8 seconds", |_| {
        part().tag(cond("UsedWarcryInPast8Seconds"))
    }),
    (
        "for each second you've been affected by a warcry buff, up to a maximum of (%d+)%%",
        |c| {
            part().tag(
                mult("AffectedByWarcryBuffDuration")
                    .limit(c.num(1))
                    .limit_total(),
            )
        },
    ),
    (
        "for each of your mines detonated recently, up to (%d+)%%",
        |c| part().tag(mult("MineDetonatedRecently").limit(c.num(1)).limit_total()),
    ),
    (
        "[fp][oe]r ?e?a?c?h? mine detonated recently, up to (%d+)%%",
        |c| part().tag(mult("MineDetonatedRecently").limit(c.num(1)).limit_total()),
    ),
    (
        "[fp][oe]r ?e?a?c?h? mine detonated recently, up to (%d+)%% per second",
        |c| part().tag(mult("MineDetonatedRecently").limit(c.num(1)).limit_total()),
    ),
    ("[fp][oe]r ?e?a?c?h? mine detonated recently", |_| {
        part().tag(mult("MineDetonatedRecently"))
    }),
    (
        "for each of your traps triggered recently, up to (%d+)%%",
        |c| part().tag(mult("TrapTriggeredRecently").limit(c.num(1)).limit_total()),
    ),
    ("for each trap triggered recently, up to (%d+)%%", |c| {
        part().tag(mult("TrapTriggeredRecently").limit(c.num(1)).limit_total())
    }),
    (
        "for each trap triggered recently, up to (%d+)%% per second",
        |c| part().tag(mult("TrapTriggeredRecently").limit(c.num(1)).limit_total()),
    ),
    ("if you[' ]h?a?ve used a fire skill recently", |_| {
        part().tag(cond("UsedFireSkillRecently"))
    }),
    ("if you[' ]h?a?ve used a cold skill recently", |_| {
        part().tag(cond("UsedColdSkillRecently"))
    }),
    (
        "if you[' ]h?a?ve used a fire skill in the past 10 seconds",
        |_| part().tag(cond("UsedFireSkillInPast10Sec")),
    ),
    (
        "if you[' ]h?a?ve used a cold skill in the past 10 seconds",
        |_| part().tag(cond("UsedColdSkillInPast10Sec")),
    ),
    (
        "if you[' ]h?a?ve used a lightning skill in the past 10 seconds",
        |_| part().tag(cond("UsedLightningSkillInPast10Sec")),
    ),
    ("if you[' ]h?a?ve summoned a totem recently", |_| {
        part().tag(cond("SummonedTotemRecently"))
    }),
    ("when you summon a totem", |_| {
        part().tag(cond("SummonedTotemRecently"))
    }),
    ("if you summoned a golem in the past 8 seconds", |_| {
        part().tag(cond("SummonedGolemInPast8Sec"))
    }),
    (
        "if you haven't summoned a totem in the past 2 seconds",
        |_| part().tag(cond("NoSummonedTotemsInPastTwoSeconds")),
    ),
    ("if you[' ]h?a?ve used a minion skill recently", |_| {
        part().tag(cond("UsedMinionSkillRecently"))
    }),
    ("if you[' ]h?a?ve used a movement skill recently", |_| {
        part().tag(cond("UsedMovementSkillRecently"))
    }),
    (
        "if you[' ]h?a?ve used an attack movement skill recently",
        |_| part().tag(cond("UsedMovementSkillRecently")),
    ),
    ("when you use a movement skill", |_| {
        part().tag(cond("UsedMovementSkillRecently"))
    }),
    ("if you haven't cast dash recently", |_| {
        part().tag(not_cond("CastDashRecently"))
    }),
    ("if you[' ]h?a?ve cast dash recently", |_| {
        part().tag(cond("CastDashRecently"))
    }),
    ("if you[' ]h?a?ve used a vaal skill recently", |_| {
        part().tag(cond("UsedVaalSkillRecently"))
    }),
    (
        "if you[' ]h?a?ve used a socketed vaal skill recently",
        |_| part().tag(cond("UsedVaalSkillRecently")),
    ),
    ("when you use a vaal skill", |_| {
        part().tag(cond("UsedVaalSkillRecently"))
    }),
    ("if you haven't used a brand skill recently", |_| {
        part().tag(not_cond("UsedBrandRecently"))
    }),
    ("if you[' ]h?a?ve used a brand skill recently", |_| {
        part().tag(cond("UsedBrandRecently"))
    }),
    ("if you[' ]h?a?ve used a retaliation skill recently", |_| {
        part().tag(cond("UsedRetaliationRecently"))
    }),
    ("if you[' ]h?a?ve spent (%d+) total mana recently", |c| {
        part().tag(mult_at_least("ManaSpentRecently", c.num(1)))
    }),
    ("if you[' ]h?a?ve spent life recently", |_| {
        part().tag(mult_at_least("LifeSpentRecently", 1.0))
    }),
    (
        "for %d+ seconds after spending a total of (%d+) mana",
        |c| part().tag(mult_at_least("ManaSpentRecently", c.num(1))),
    ),
    ("if you've impaled an enemy recently", |_| {
        part().tag(cond("ImpaledRecently"))
    }),
    ("if you've changed stance recently", |_| {
        part().tag(cond("ChangedStanceRecently"))
    }),
    ("if you've gained a power charge recently", |_| {
        part().tag(cond("GainedPowerChargeRecently"))
    }),
    ("if you haven't gained a power charge recently", |_| {
        part().tag(not_cond("GainedPowerChargeRecently"))
    }),
    ("if you haven't gained a frenzy charge recently", |_| {
        part().tag(not_cond("GainedFrenzyChargeRecently"))
    }),
    ("if you've stopped taking damage over time recently", |_| {
        part().tag(cond("StoppedTakingDamageOverTimeRecently"))
    }),
    ("if you've used an amethyst flask recently", |_| {
        part().tag(cond("UsedAmethystFlaskRecently"))
    }),
    ("if you've used a ruby flask recently", |_| {
        part().tag(cond("UsedRubyFlaskRecently"))
    }),
    ("if you've used a sapphire flask recently", |_| {
        part().tag(cond("UsedSapphireFlaskRecently"))
    }),
    ("if you've used a topaz flask recently", |_| {
        part().tag(cond("UsedTopazFlaskRecently"))
    }),
];
