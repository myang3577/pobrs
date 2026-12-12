//! The short view of the boxes, which the tab shows without "Show Advanced Info" (the labels of
//! upstream `PartyTab:ParseBuffs`).

use std::collections::BTreeMap;

use super::buffs::{BuffGroup, BuffList};
use super::formatted::{FormattedMod, FormattedValue};
use super::{PartyBox, PartyBuffs};

impl PartyBuffs {
    /// The lines of the short view of a box. Party Member Stats and Enemy Conditions have none.
    #[must_use]
    pub fn summary(&self, b: PartyBox, enemy_mods_text: &str) -> Vec<String> {
        match b {
            PartyBox::Aura => aura_summary(&self.auras),
            PartyBox::Curse => effect_lines(self.curses.group("Curse")),
            PartyBox::Warcry => effect_lines(self.warcries.group("Warcry")),
            PartyBox::Link => effect_lines(self.links.group("Link")),
            PartyBox::EnemyMods => enemy_mods_summary(enemy_mods_text),
            PartyBox::PartyMemberStats | PartyBox::EnemyConditions => Vec::new(),
        }
    }
}

fn effect_line(name: &str, effect: f64) -> String {
    format!("{name}: {effect}%")
}

/// `<name>: <effect>%` for each buff of a group, sorted.
fn effect_lines(group: Option<&BuffGroup>) -> Vec<String> {
    let mut lines: Vec<String> = group
        .into_iter()
        .flat_map(|g| &g.buffs)
        .map(|(name, buff)| effect_line(name, buff.effect_mult))
        .collect();
    lines.sort();
    lines
}

fn mod_line(m: &FormattedMod) -> String {
    let kind = if m.mod_type == "FLAG" {
        String::new()
    } else {
        format!("{} ", m.mod_type)
    };
    let value = match m.value {
        FormattedValue::True => "true".to_owned(),
        FormattedValue::Number(n) => n.to_string(),
    };
    format!("  {kind}{}: {value}", m.name)
}

fn aura_summary(list: &BuffList) -> Vec<String> {
    let auras = list.group("Aura");
    let debuffs = list.group("AuraDebuff");
    let mut lines: Vec<String> = Vec::new();
    for group in auras.into_iter().chain(debuffs) {
        let is_debuff = debuffs.is_some_and(|d| std::ptr::eq(d, group));
        for (name, buff) in &group.buffs {
            if !is_debuff || auras.is_none_or(|a| !a.buffs.contains_key(name)) {
                lines.push(effect_line(name, buff.effect_mult));
            }
        }
        lines.extend(
            group
                .vaal
                .iter()
                .map(|(name, buff)| effect_line(name, buff.effect_mult)),
        );
    }
    lines.sort();
    if let Some(extra) = list
        .group("extraAura")
        .and_then(|g| g.buffs.get("extraAura"))
    {
        lines.push("extraAuras:".to_owned());
        lines.extend(extra.mods.iter().map(mod_line));
    }
    if let Some(other) = list.group("otherEffects") {
        lines.push("otherEffects:".to_owned());
        lines.extend(other.buffs.values().flat_map(|b| &b.mods).map(mod_line));
    }
    lines
}

/// `<name>: True <type>, ...` for each named block of modifiers. Upstream writes `True` for every
/// value.
fn enemy_mods_summary(text: &str) -> Vec<String> {
    let mut blocks: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    let mut name = "";
    for line in text.split('\n') {
        if line.contains('|') {
            if let Some(m) = FormattedMod::parse(line) {
                let kind = if m.mod_type == "FLAG" {
                    ""
                } else {
                    &m.mod_type
                };
                blocks
                    .entry(name)
                    .or_default()
                    .push(format!(" True {kind}, "));
            }
        } else {
            name = line;
            if !name.is_empty() {
                blocks.entry(name).or_default();
            }
        }
    }
    blocks
        .into_iter()
        .map(|(name, values)| format!("{name}:{}", values.concat()))
        .collect()
}
