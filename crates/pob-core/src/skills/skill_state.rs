//! Stats of a calculation, and the state of its skill that decides which stats show.

use std::collections::{BTreeMap, BTreeSet};

/// Sets a stat that can be infinite. A value that is not a number removes the stat.
pub fn set_unbounded_stat(stats: &mut BTreeMap<String, f64>, name: &str, value: f64) {
    if value.is_nan() {
        stats.remove(name);
    } else {
        stats.insert(name.to_owned(), value);
    }
}

/// Skill flags and skill data of the skill that an actor uses.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SkillState {
    /// Skill flags that are set (upstream `skillFlags`), such as `attack` or `showAverage`.
    pub flags: BTreeSet<String>,
    /// Names of the skill data that is set (upstream `skillData`).
    pub data: BTreeSet<String>,
    /// How the calculation uses the skill (`infoMessage`), such as "3 Mirage Archers using
    /// Lightning Arrow". A `:` separates the lines of a long message.
    pub info_message: Option<String>,
    /// Second message, which the sidebar shows in grey (`infoMessage2`).
    pub info_message2: Option<String>,
    /// Why the skill cannot be used (`disableReason`), such as "This skill requires a Shield".
    pub disable_reason: Option<String>,
}

impl SkillState {
    /// Sets or clears a skill flag.
    pub fn set_flag(&mut self, name: &str, value: bool) {
        if value {
            self.flags.insert(name.to_owned());
        } else {
            self.flags.remove(name);
        }
    }

    /// Returns whether a skill flag is set.
    #[must_use]
    pub fn has_flag(&self, name: &str) -> bool {
        self.flags.contains(name)
    }

    /// Disables the skill for the reason `reason` (`skillFlags.disable` and `disableReason`).
    pub fn disable(&mut self, reason: Option<&str>) {
        self.set_flag("disable", true);
        self.disable_reason = reason.map(str::to_owned);
    }

    /// Sets the message, unless the skill has one (`infoMessage = infoMessage or message`).
    pub fn set_info_if_none(&mut self, message: impl Into<String>) {
        self.info_message.get_or_insert_with(|| message.into());
    }

    /// Sets the message of a skill that the player casts because nothing triggers it.
    pub fn set_self_cast_info(&mut self, message: impl Into<String>) {
        self.info_message = Some(message.into());
        self.info_message2 = Some("DPS reported assuming Self-Cast".to_owned());
    }

    /// Sets the flags of the rows of player versus player damage, from the flags of the skill
    /// (`CalcOffence.lua`, "Calculate `PvP` values").
    pub fn set_pvp_flags(&mut self) {
        self.set_flag("isPvP", true);
        self.set_flag("notAttackPvP", !self.has_flag("attack"));
        for (flag, pvp) in [
            ("attack", "attackPvP"),
            ("weapon1Attack", "weapon1AttackPvP"),
            ("weapon2Attack", "weapon2AttackPvP"),
            ("notAverage", "notAveragePvP"),
        ] {
            let set = self.has_flag(flag);
            self.set_flag(pvp, set);
        }
    }
}
