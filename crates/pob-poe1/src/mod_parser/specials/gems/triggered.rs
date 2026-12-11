//! Skills that an item triggers with a chance, and curses on hit.

use pob_core::mod_db::ModValue;

use crate::mod_parser::modifier::{ModFields, list, skill_data, skill_mod};
use crate::mod_parser::specials::Special;
use crate::mod_parser::specials::effects::{extra_support, trigger_curse, trigger_skill};
use crate::mod_parser::tag::skill_id;

pub(super) static TRIGGERED: &[Special] = &[
    (
        "(%d+)%% chance to trigger level (%d+) (.+) [ow][nh]e?n? ?y?o?u? kill ?a?n? ?e?n?e?m?y?",
        |c| trigger_skill(c.text(3), c.num(2)).chance(c.num(1)).mods(),
    ),
    (
        "(%d+)%% chance to trigger level (%d+) (.+) when you use a socketed skill",
        |c| trigger_skill(c.text(3), c.num(2)).chance(c.num(1)).mods(),
    ),
    (
        "(%d+)%% chance to trigger level (%d+) (.+) when you gain avian's might or avian's flight",
        |c| trigger_skill(c.text(3), c.num(2)).chance(c.num(1)).mods(),
    ),
    (
        "(%d+)%% chance to trigger level (%d+) (.+) on critical strike with this weapon",
        |c| {
            trigger_skill(c.text(3), c.num(2))
                .chance(c.num(1))
                .on_crit()
                .mods()
        },
    ),
    (
        "(%d+)%% chance to trigger level (%d+) (.+) when you or a nearby ally kill an enemy, or hit a rare or unique enemy",
        |c| trigger_skill(c.text(3), c.num(2)).chance(c.num(1)).mods(),
    ),
    (
        "(%d+)%% chance to trigger (.+) when you kill an enemy",
        |c| trigger_skill(c.text(2), 1.0).chance(c.num(1)).mods(),
    ),
    (
        "(%d+)%% chance to [ct][ar][si][tg]g?e?r? level (%d+) (.+) on %a+",
        |c| trigger_skill(c.text(3), c.num(2)).chance(c.num(1)).mods(),
    ),
    (
        "attack with level (%d+) (.+) when you kill a bleeding enemy",
        |c| trigger_skill(c.text(2), c.num(1)).mods(),
    ),
    (
        "triggers? level (%d+) (.+) when you kill a bleeding enemy",
        |c| trigger_skill(c.text(2), c.num(1)).mods(),
    ),
    (
        "curse enemies with (.-) on hit if (%d+) (%a+) items are equipped",
        |c| {
            trigger_skill(c.text(1), 1.0)
                .no_supports()
                .if_items(c.text(3), c.num(2))
                .mods()
        },
    ),
    ("curse enemies with (%D+) on %a+", |c| {
        trigger_skill(c.text(1), 1.0).no_supports().mods()
    }),
    (
        "curse enemies with (%D+) on %a+, with (%d+)%% increased effect",
        |c| trigger_curse(c.text(1), c.num(2)),
    ),
    (
        "curse enemies with (%D+) on %a+, with (%d+)%% reduced effect",
        |c| trigger_curse(c.text(1), -c.num(2)),
    ),
    (
        "%d+%% chance to curse n?o?n?%-?c?u?r?s?e?d? ?enemies with (%D+) on %a+, with (%d+)%% increased effect",
        |c| trigger_curse(c.text(1), c.num(2)),
    ),
    (
        "%d+%% chance to curse n?o?n?%-?c?u?r?s?e?d? ?enemies with (%D+) on %a+",
        |c| trigger_skill(c.text(1), 1.0).no_supports().mods(),
    ),
    (
        "curse enemies with level (%d+) (%D+) on %a+, which can apply to hexproof enemies",
        |c| {
            trigger_skill(c.text(2), c.num(1))
                .no_supports()
                .ignore_hexproof()
                .mods()
        },
    ),
    ("curse enemies with level (%d+) (.+) on %a+", |c| {
        trigger_skill(c.text(2), c.num(1)).no_supports().mods()
    }),
    ("[ct][ar][si][tg]g?e?r?s? (.+) on %a+", |c| {
        trigger_skill(c.text(1), 1.0).no_supports().mods()
    }),
    ("[at][tr][ti][ag][cg][ke]r? (.+) on %a+", |c| {
        trigger_skill(c.text(1), 1.0).no_supports().mods()
    }),
    ("[at][tr][ti][ag][cg][ke]r? with (.+) on %a+", |c| {
        trigger_skill(c.text(1), 1.0).no_supports().mods()
    }),
    ("[ct][ar][si][tg]g?e?r?s? (.+) when hit", |c| {
        trigger_skill(c.text(1), 1.0).no_supports().mods()
    }),
    ("[at][tr][ti][ag][cg][ke]r? (.+) when hit", |c| {
        trigger_skill(c.text(1), 1.0).no_supports().mods()
    }),
    ("[at][tr][ti][ag][cg][ke]r? with (.+) when hit", |c| {
        trigger_skill(c.text(1), 1.0).no_supports().mods()
    }),
    (
        "[ct][ar][si][tg]g?e?r?s? (.+) when your skills or minions kill",
        |c| trigger_skill(c.text(1), 1.0).no_supports().mods(),
    ),
    (
        "[at][tr][ti][ag][cg][ke]r? (.+) when you take a critical strike",
        |c| trigger_skill(c.text(1), 1.0).no_supports().mods(),
    ),
    (
        "[at][tr][ti][ag][cg][ke]r? with (.+) when you take a critical strike",
        |c| trigger_skill(c.text(1), 1.0).no_supports().mods(),
    ),
    ("trigger commandment of inferno on critical strike", |_| {
        vec![
            list(
                "ExtraSkill",
                &[
                    (
                        "skillId",
                        ModValue::from("UniqueEnchantmentOfInfernoOnCrit"),
                    ),
                    ("level", ModValue::Number(1.0)),
                    ("noSupports", ModValue::Bool(true)),
                    ("triggered", ModValue::Bool(true)),
                ],
            ),
            skill_mod(skill_data("triggerOnCrit", ModValue::Bool(true)))
                .tag(skill_id("UniqueEnchantmentOfInfernoOnCrit")),
        ]
    }),
    ("trigger (.+) on critical strike", |c| {
        trigger_skill(c.text(1), 1.0).no_supports().on_crit().mods()
    }),
    ("triggers? (.+) when you take a critical strike", |c| {
        trigger_skill(c.text(1), 1.0).no_supports().mods()
    }),
    (
        "socketed [%a+]* ?gems a?r?e? ?supported by level (%d+) (.+)",
        |c| extra_support(c.text(2), c.num(1), None, false),
    ),
    (
        "socketed [%a+]* ?spells a?r?e? ?supported by level (%d+) (.+)",
        |c| extra_support(c.text(2), c.num(1), None, false),
    ),
    (
        "skills from equipped (.+) are supported by level (%d+) (.+)",
        |c| extra_support(c.text(3), c.num(2), Some(c.text(1)), false),
    ),
];
