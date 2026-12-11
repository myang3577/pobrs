//! Modifiers and weapon damage of a skill that also apply to another stat
//! (`CalcOffence.lua:574-947`).

mod weapon_damage;

use pob_core::mod_db::{EvalConfig, KeywordFlags, Mod, ModFlags, ModStore, ModType, ModValue};

use super::{MainSkill, SkillActor};
use crate::calc::modlib::scale_limit_tag;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// Increases of one stat that also increase another stat.
struct Transfer {
    /// Flag that enables the transfer.
    flag: &'static str,
    from: &'static str,
    /// Flags of the modifiers that the transfer can take.
    query: ModFlags,
    keywords: KeywordFlags,
    /// Flags that a modifier needs.
    needs: ModFlags,
    to: &'static str,
    /// Flags that the new modifier loses and gets.
    flags: (ModFlags, ModFlags),
    /// Name of the modifier that scales the transfer.
    improved: Option<&'static str>,
    /// Share of the value that applies to the other stat. `None` applies all of it.
    share: Option<f64>,
}

const PLAIN: Transfer = Transfer {
    flag: "",
    from: "",
    query: ModFlags::NONE,
    keywords: KeywordFlags::NONE,
    needs: ModFlags::NONE,
    to: "",
    flags: (ModFlags::NONE, ModFlags::NONE),
    improved: None,
    share: None,
};

const CLAW: Transfer = Transfer {
    query: ModFlags::CLAW.union(ModFlags::HIT),
    needs: ModFlags::CLAW,
    flags: (ModFlags::CLAW, ModFlags::UNARMED),
    ..PLAIN
};

const TRANSFERS: [Transfer; 10] = [
    Transfer {
        flag: "EvasionAppliesToSpellDamage",
        from: "Evasion",
        to: "Damage",
        flags: (ModFlags::NONE, ModFlags::SPELL),
        ..PLAIN
    },
    Transfer {
        flag: "CastSpeedAppliesToAttacks",
        from: "Speed",
        query: ModFlags::CAST,
        needs: ModFlags::CAST,
        to: "Speed",
        flags: (ModFlags::CAST, ModFlags::ATTACK),
        improved: Some("ImprovedCastSpeedAppliesToAttacks"),
        ..PLAIN
    },
    Transfer {
        flag: "ClawDamageAppliesToUnarmed",
        from: "Damage",
        keywords: KeywordFlags::HIT,
        to: "Damage",
        flags: (ModFlags::CLAW, ModFlags::UNARMED.union(ModFlags::MELEE)),
        ..CLAW
    },
    Transfer {
        flag: "ClawAttackSpeedAppliesToUnarmed",
        from: "Speed",
        query: ModFlags::CLAW.union(ModFlags::HIT).union(ModFlags::ATTACK),
        needs: ModFlags::CLAW.union(ModFlags::ATTACK),
        to: "Speed",
        ..CLAW
    },
    Transfer {
        flag: "ClawCritChanceAppliesToUnarmed",
        from: "CritChance",
        to: "CritChance",
        ..CLAW
    },
    Transfer {
        flag: "ManaAppliesToShockEffect",
        from: "Mana",
        to: "EnemyShockEffect",
        improved: Some("ImprovedManaAppliesToShockEffect"),
        share: Some(1.0),
        ..PLAIN
    },
    Transfer {
        flag: "LightRadiusAppliesToAccuracy",
        from: "LightRadius",
        to: "Accuracy",
        ..PLAIN
    },
    Transfer {
        flag: "LightRadiusAppliesToAreaOfEffect",
        from: "LightRadius",
        to: "AreaOfEffect",
        share: Some(0.5),
        ..PLAIN
    },
    Transfer {
        flag: "LightRadiusAppliesToDamage",
        from: "LightRadius",
        to: "Damage",
        ..PLAIN
    },
    Transfer {
        flag: "CastSpeedAppliesToTrapThrowingSpeed",
        from: "Speed",
        query: ModFlags::CAST,
        to: "TrapThrowingSpeed",
        flags: (ModFlags::CAST, ModFlags::NONE),
        ..PLAIN
    },
];

impl Transfer {
    fn mods(&self, db: &dyn ModStore, cfg: &EvalConfig) -> Vec<Mod> {
        if !db.flag(&[self.flag], &EvalConfig::default()) {
            return Vec::new();
        }
        let improved = self.improved.and_then(|name| db.max_val(&[name], cfg));
        let ratio = improved.unwrap_or(100.0) / 100.0;
        let query = EvalConfig {
            flags: self.query,
            keyword_flags: self.keywords,
            ..EvalConfig::default()
        };
        db.tabulate(Some(ModType::Inc), &[self.from], &query)
            .into_iter()
            .filter(|entry| entry.source_mod.flags.contains(self.needs))
            .filter_map(|entry| self.convert(entry.source_mod, ratio))
            .collect()
    }

    fn convert(&self, mut m: Mod, ratio: f64) -> Option<Mod> {
        let value = m.value.as_number()? * ratio;
        let value = self.share.map_or(value, |share| (value * share).floor());
        m.value = ModValue::Number(value);
        self.to.clone_into(&mut m.name);
        let (lost, added) = self.flags;
        m.flags = ModFlags::from_bits(m.flags.bits() & !lost.bits()) | added;
        for tag in &mut m.tags {
            scale_limit_tag(tag, ratio);
        }
        Some(m)
    }
}

/// Defences that increase a stat of the skills: the flag, the modifier, and the defence.
const DEFENCES: [(&str, &str, ModType, &str); 5] = [
    (
        "CritChanceIncreasedByUncappedLightningRes",
        "CritChance",
        ModType::Inc,
        "LightningResistTotal",
    ),
    (
        "CritChanceIncreasedByLightningRes",
        "CritChance",
        ModType::Inc,
        "LightningResist",
    ),
    (
        "CritChanceIncreasedByOvercappedLightningRes",
        "CritChance",
        ModType::Inc,
        "LightningResistOverCap",
    ),
    (
        "CritChanceIncreasedBySpellSuppressChance",
        "CritChance",
        ModType::Inc,
        "SpellSuppressionChance",
    ),
    (
        "FirePenIncreasedByUncappedFireRes",
        "FirePenetration",
        ModType::Base,
        "FireResistOverCap",
    ),
];

/// Modifiers that a skill with the modifiers `db` gets from its other modifiers, the defences of
/// the player, and the weapons.
pub(in crate::calc::offence) fn mods(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &Poe1CalcOutput,
) -> Vec<Mod> {
    if skill.actor != SkillActor::Player {
        return Vec::new();
    }
    let mut mods: Vec<Mod> = TRANSFERS
        .iter()
        .flat_map(|transfer| transfer.mods(db, cfg))
        .collect();
    for (flag, name, mod_type, defence) in DEFENCES {
        if db.flag(&[flag], &EvalConfig::default()) {
            let own = out.stats.get(defence);
            let value = own.or_else(|| env.db.state.stats.get(defence));
            let value = value.copied().unwrap_or(0.0);
            mods.push(Mod::number(name, mod_type, value).with_source(defence));
        }
    }
    mods.extend(weapon_damage::mods(env, db, cfg));
    mods
}
