//! Whole-line specials for recovery, suppression, and skill cost lines of real `PoE 1` builds.

use pob_core::mod_db::{Mod, ModTag, ModType, PercentStatTag};

use super::scan::Captures;
use super::spec::skill_type;
use super::special::num;

type Build = fn(&Captures) -> Vec<Mod>;

fn percent_of(name: &str, stat: &str, percent: f64) -> Vec<Mod> {
    let tag = ModTag::PercentStat(PercentStatTag {
        stat: stat.to_owned(),
        percent: Some(percent),
        ..PercentStatTag::default()
    });
    vec![Mod::number(name, ModType::Base, 1.0).with_tag(tag)]
}

/// Template and builder pairs. A template must match the whole normalized line.
pub(super) static UTILITY_SPECIALS: &[(&str, Build)] = &[
    ("prevent $% of suppressed spell damage", |c| {
        vec![Mod::number("SpellSuppressionEffect", ModType::Base, num(c))]
    }),
    ("recover #% of life on kill", |c| {
        percent_of("LifeOnKill", "Life", num(c))
    }),
    ("recover # energy shield when you block spell damage", |c| {
        vec![Mod::number(
            "EnergyShieldOnSpellBlock",
            ModType::Base,
            num(c),
        )]
    }),
    (
        "dexterity provides no inherent bonus to evasion rating",
        |_| vec![Mod::flag("NoDexBonusToEvasion")],
    ),
    ("ignore all movement penalties from armour", |_| {
        vec![Mod::flag("Condition:IgnoreMovementPenalties")]
    }),
    ("non-channelling skills have $ to total mana cost", |c| {
        let tag = ModTag::SkillType {
            skill_type: skill_type::CHANNEL,
            neg: true,
        };
        vec![Mod::number("ManaCost", ModType::Base, num(c)).with_tag(tag)]
    }),
];
