//! The Party Member Stats, Enemy Conditions, and Enemy Modifiers boxes (upstream
//! `PartyTab:ParseBuffs`).

use std::collections::{BTreeMap, BTreeSet};

use super::formatted::{FormattedMod, FormattedValue, lua_number};
use crate::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModTag};

/// Flags and stats of the party members (upstream `actor.modDB` and `actor.output`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PartyMember {
    /// Names of the `FLAG` modifiers, for example `PartyMemberFortifyEqualToYours`.
    pub flags: BTreeSet<String>,
    /// Stats by output key. A key of a nested table is `<table>.<key>`, for example
    /// `MainHand.CritChance`.
    pub stats: BTreeMap<String, f64>,
}

impl PartyMember {
    /// Reads the Party Member Stats box.
    pub(super) fn parse(text: &str) -> Self {
        let mut member = Self::default();
        for line in text.split('\n') {
            if line.contains('=') {
                member.read_stat(line);
            } else if !line.is_empty() {
                member.flags.insert(line.to_owned());
            }
        }
        member
    }

    /// The value of a stat.
    #[must_use]
    pub fn stat(&self, key: &str) -> Option<f64> {
        self.stats.get(key).copied()
    }

    /// Reads a stat that the party member shares only if it has the given flag.
    #[must_use]
    pub fn shared_stat(&self, flag: &str, key: &str) -> Option<f64> {
        self.stat(key).filter(|_| self.flags.contains(flag))
    }

    /// Resolves the imported stats read by a link. The remaining tags still apply to its recipient.
    #[must_use]
    pub fn resolve_link_stats(&self, mut modifier: Mod) -> Option<Mod> {
        let mut stat_tags = Vec::new();
        modifier.tags.retain(|tag| {
            if let Some(tag) = own_link_tag(tag) {
                stat_tags.push(tag);
                false
            } else {
                true
            }
        });
        if !stat_tags.is_empty() {
            let mut stats = ModDB::new();
            for (name, value) in &self.stats {
                stats.state.set_stat(name, *value);
            }
            let mut query = Mod::new(&modifier.name, modifier.mod_type, modifier.value);
            query.tags = stat_tags;
            modifier.value = stats.eval_mod(&query, &EvalConfig::default())?;
        }
        Some(modifier)
    }

    fn read_stat(&mut self, line: &str) {
        if let Some((k1, rest)) = line.split_once('.')
            && let Some((k2, value)) = rest.split_once('=')
            && is_key(k1)
            && is_key(k2)
            && !value.is_empty()
        {
            self.set(format!("{k1}.{k2}"), lua_number(value));
        } else if line.contains('|') {
            let Some((head, value)) = line.rsplit_once('=') else {
                return;
            };
            let Some((key, tags)) = head.split_once('|') else {
                return;
            };
            let key = trailing_key(key);
            let Some(mut value) = lua_number(value) else {
                return;
            };
            for tag in tags.split('|') {
                match tag {
                    "percent" => value /= 100.0,
                    "max" => value = value.max(self.stats.get(key).copied().unwrap_or(1.0)),
                    _ => {}
                }
            }
            self.stats.insert(key.to_owned(), value);
        } else if let Some((key, value)) = line.split_once('=') {
            self.set(trailing_key(key).to_owned(), lua_number(value));
        }
    }

    fn set(&mut self, key: String, value: Option<f64>) {
        match value {
            Some(value) => self.stats.insert(key, value),
            None => self.stats.remove(&key),
        };
    }
}

fn own_link_tag(tag: &ModTag) -> Option<ModTag> {
    let mut tag = tag.clone();
    let actor = match &mut tag {
        ModTag::PerStat(data) => &mut data.actor,
        ModTag::PercentStat(data) => &mut data.actor,
        _ => return None,
    };
    if actor.as_deref() != Some("partyMembers") {
        return None;
    }
    *actor = None;
    Some(tag)
}

/// Whether `text` matches `[%w ]-%w+`.
fn is_key(text: &str) -> bool {
    text.chars().all(|c| c.is_ascii_alphanumeric() || c == ' ')
        && text.ends_with(|c: char| c.is_ascii_alphanumeric())
}

/// The part of `text` that `([%w ]-%w+)` matches before a separator: its last letters, digits, and
/// spaces.
fn trailing_key(text: &str) -> &str {
    let start = text
        .rfind(|c: char| !(c.is_ascii_alphanumeric() || c == ' '))
        .map_or(0, |at| at + 1);
    text[start..].trim_start()
}

/// The modifiers of the Enemy Conditions box: a flag `Condition:Party:<name>` for each line.
pub(super) fn enemy_conditions(text: &str) -> Vec<FormattedMod> {
    text.split('\n')
        .filter(|line| !line.is_empty())
        .map(|line| FormattedMod {
            value: FormattedValue::True,
            source: "Party".to_owned(),
            name: line.replace("Condition:", "Condition:Party:"),
            mod_type: "FLAG".to_owned(),
            flags: "-".to_owned(),
            keyword_flags: "-".to_owned(),
            tags: Vec::new(),
        })
        .collect()
}

/// The modifiers of the Enemy Modifiers box. Lines without `|` are names.
pub(super) fn enemy_mods(text: &str) -> Vec<FormattedMod> {
    text.split('\n')
        .filter(|line| line.contains('|'))
        .filter_map(FormattedMod::parse)
        .map(|mut m| {
            m.source = format!("Party{}", m.source);
            m
        })
        .collect()
}
