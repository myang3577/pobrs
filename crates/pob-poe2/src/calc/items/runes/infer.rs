//! Infers the socketed runes of an item from its rune lines (`Item.lua:1385-1620`).
//!
//! The lines of the inferred runes are rebuilt from the rune tables, so the effect of socketed
//! items applies once. The wording `increased effect of Socketed Items` has no modifier upstream.

use std::collections::HashMap;

use pob_data_gen::game_data::{BaseItemDef, GameDataBundle, RuneDef, RuneSlotMods};

use crate::item::{Item, LineFlag, apply_range};

pub(super) const BONDED_PREFIX: &str = "Bonded: ";
/// Tolerance of `Item.lua` for sums of rune values.
const EPSILON: f64 = 1e-9;

/// Effect of socketed items in percent, by wording.
#[derive(Default)]
pub(super) struct SocketedEffects {
    pub(super) augment: f64,
    pub(super) rune: f64,
    pub(super) soul_core: f64,
}

impl SocketedEffects {
    pub(super) fn of_item(item: &Item) -> Self {
        let mut effects = Self::default();
        for line in item
            .active_lines()
            .into_iter()
            .filter(|l| !l.has(LineFlag::Disabled))
        {
            let text = line.text();
            let Some((number, rest)) = text.split_once("% ") else {
                continue;
            };
            let sign = match rest.split_whitespace().next() {
                Some("increased") => 1.0,
                Some("reduced") => -1.0,
                _ => continue,
            };
            let Ok(value) = number.trim().parse::<f64>() else {
                continue;
            };
            if rest.ends_with("effect of Socketed Augment Items") {
                effects.augment += value * sign;
            } else if rest.ends_with("effect of Socketed Runes") {
                effects.rune += value * sign;
            } else if rest.ends_with("effect of Socketed Soul Cores") {
                effects.soul_core += value * sign;
            }
        }
        effects
    }

    /// Effect modifier of one augment type as a fraction. A line of unknown type only gets the
    /// general effect (`ApplySocketedRuneDisplayScalars`).
    pub(super) fn modifier(&self, kind: Option<&str>) -> f64 {
        let specific = match kind {
            Some("SoulCore") => self.soul_core,
            Some("Rune") => self.rune,
            _ => 0.0,
        };
        (self.augment + specific) / 100.0
    }
}

/// One rune that can produce a line, with the values of that line.
pub(super) struct GroupedRune {
    name: String,
    values: Vec<f64>,
}

/// Splits a line at its numbers (`getRuneLineParts`).
pub(super) fn line_parts(line: &str) -> (String, Vec<f64>) {
    let mut stripped = String::new();
    let mut values = Vec::new();
    let mut chars = line.char_indices().peekable();
    while let Some((start, c)) = chars.next() {
        if !c.is_ascii_digit() {
            stripped.push(c);
            continue;
        }
        let mut end = start + 1;
        if let Some(&(i, '.')) = chars.peek() {
            chars.next();
            end = i + 1;
        }
        while let Some(&(i, d)) = chars.peek() {
            if !d.is_ascii_digit() {
                break;
            }
            chars.next();
            end = i + 1;
        }
        values.push(line[start..end].parse::<f64>().unwrap_or(0.0));
        stripped.push('#');
    }
    if values.is_empty() {
        values.push(1.0);
    }
    (stripped, values)
}

pub(super) fn add_values(a: &[f64], b: &[f64]) -> Vec<f64> {
    (0..a.len().max(b.len()))
        .map(|i| a.get(i).unwrap_or(&0.0) + b.get(i).unwrap_or(&0.0))
        .collect()
}

fn values_at(values: &[f64], i: usize) -> f64 {
    values.get(i).copied().unwrap_or(0.0)
}

fn sets_equal(a: &[f64], b: &[f64]) -> bool {
    (0..a.len().max(b.len())).all(|i| (values_at(a, i) - values_at(b, i)).abs() <= EPSILON)
}

fn exceeds(sum: &[f64], target: &[f64]) -> bool {
    (0..sum.len().max(target.len())).any(|i| values_at(sum, i) > values_at(target, i) + EPSILON)
}

/// Search state of `findRuneCombination`.
struct Search<'a> {
    group: &'a [GroupedRune],
    target: &'a [f64],
    max_runes: usize,
    counts: Vec<usize>,
    best: Option<(usize, Vec<usize>)>,
}

impl Search<'_> {
    fn run(&mut self, start: usize, count: usize, sum: &[f64]) {
        if sets_equal(sum, self.target) {
            if self.best.as_ref().is_none_or(|(best, _)| count < *best) {
                self.best = Some((count, self.counts.clone()));
            }
            return;
        }
        if count >= self.max_runes || self.best.as_ref().is_some_and(|(best, _)| count >= *best) {
            return;
        }
        for index in start..self.group.len() {
            let rune = &self.group[index];
            let next = add_values(sum, &rune.values);
            if exceeds(&next, self.target) {
                continue;
            }
            self.counts[index] += 1;
            self.run(index, count + 1, &next);
            self.counts[index] -= 1;
        }
    }
}

/// Finds the fewest runes whose values add up to `target`.
fn find_combination(group: &[GroupedRune], target: &[f64], max_runes: usize) -> Option<Vec<usize>> {
    let mut search = Search {
        group,
        target,
        max_runes,
        counts: vec![0; group.len()],
        best: None,
    };
    search.run(0, 0, &[]);
    search.best.map(|(_, counts)| counts)
}

pub(super) struct AugmentTypes {
    broad: Option<&'static str>,
    specific: String,
    /// More item types for soul cores only (`socketedSoulCoreTypes`).
    soul_cores: Vec<String>,
}

impl AugmentTypes {
    /// Tags that influence runes add (`Data.lua`, `runeInfluences`).
    pub(super) fn influences(&self) -> &'static [&'static str] {
        match (self.specific.as_str(), self.broad) {
            ("boots", _) => &["chronomancy"],
            ("gloves", _) => &["marksman", "decay"],
            ("helmet", _) => &["berserking"],
            ("body armour", _) => &["soul"],
            (_, Some("weapon" | "caster")) => &["destruction"],
            _ => &[],
        }
    }

    pub(super) fn slots<'a>(&self, rune: &'a RuneDef) -> impl Iterator<Item = &'a RuneSlotMods> {
        rune.slots.iter().filter(move |slot| {
            self.broad == Some(slot.slot.as_str())
                || slot.slot == self.specific
                || (slot.kind == "SoulCore" && self.soul_cores.contains(&slot.slot))
        })
    }
}

/// Rune item types of a base (`GetSocketedAugmentTypes`), with the soul core types that the
/// lines of the item add.
pub(super) fn augment_types(
    base: &BaseItemDef,
    type_override: Option<String>,
    soul_cores: Vec<String>,
) -> AugmentTypes {
    if let Some(specific) = type_override {
        return AugmentTypes {
            broad: Some("armour"),
            specific,
            soul_cores,
        };
    }
    let has_tag = |tag: &str| base.tags.iter().any(|t| t == tag);
    let broad = if base.weapon.is_some() {
        Some("weapon")
    } else if base.armor.is_some() {
        Some("armour")
    } else if has_tag("wand") || has_tag("staff") || has_tag("sceptre") {
        Some("caster")
    } else {
        None
    };
    let item_type = base.item_type.to_lowercase();
    let sub_type = base.sub_type.as_deref().map(str::to_lowercase);
    let specific = match sub_type.as_deref() {
        Some("warstaff") => "quarterstaff".to_owned(),
        Some("armour") if item_type == "shield" => "tower shield".to_owned(),
        Some("evasion") if item_type == "shield" => "buckler".to_owned(),
        Some("armour/evasion") if item_type == "shield" => "targe".to_owned(),
        Some("armour/energy shield") if item_type == "shield" => "crest shield".to_owned(),
        _ => item_type,
    };
    AugmentTypes {
        broad,
        specific,
        soul_cores,
    }
}

/// Values of one rune line with the effect modifier of the item applied.
fn scaled_parts(line: &str, modifier: f64) -> (String, Vec<f64>) {
    if modifier == 0.0 {
        line_parts(line)
    } else {
        line_parts(&apply_range(line, 1.0, 1.0 + modifier))
    }
}

/// Orders runes with larger values first (`compareRuneValueSets`).
fn by_values_descending(a: &GroupedRune, b: &GroupedRune) -> std::cmp::Ordering {
    let len = a.values.len().max(b.values.len());
    (0..len)
        .map(|i| values_at(&b.values, i).total_cmp(&values_at(&a.values, i)))
        .find(|o| o.is_ne())
        .unwrap_or(std::cmp::Ordering::Equal)
}

/// Groups the runes that fit `base` by the text of the line they grant. Bonded lines are left
/// out. Values include the effect modifiers of the item.
pub(super) fn group_runes(
    data: &GameDataBundle,
    types: &AugmentTypes,
    effects: &SocketedEffects,
) -> HashMap<String, Vec<GroupedRune>> {
    let mut grouped: HashMap<String, Vec<GroupedRune>> = HashMap::new();
    let fitting = data
        .runes
        .iter()
        .flat_map(|rune| types.slots(rune).map(move |slot| (rune, slot)));
    for (rune, slot) in fitting {
        let modifier = effects.modifier(Some(&slot.kind));
        for line in &slot.lines {
            let (key, values) = scaled_parts(line, modifier);
            let entries = grouped.entry(key).or_default();
            if let Some(existing) = entries.iter_mut().find(|r| r.name == rune.name) {
                existing.values = add_values(&existing.values, &values);
            } else {
                entries.push(GroupedRune {
                    name: rune.name.clone(),
                    values,
                });
            }
        }
    }
    for entries in grouped.values_mut() {
        entries.sort_by(by_values_descending);
    }
    grouped
}

/// Returns the names of the runes whose lines produce the rune lines of `item`. Each name
/// repeats once per socketed rune.
pub(super) fn infer_runes(item: &Item, grouped: &HashMap<String, Vec<GroupedRune>>) -> Vec<String> {
    let sockets = usize::try_from(item.listed_sockets()).unwrap_or(0);
    let mut remaining = sockets;
    let mut inferred: HashMap<String, usize> = HashMap::new();
    let mut names = Vec::new();
    for line in item
        .active_lines()
        .into_iter()
        .filter(|l| l.has(LineFlag::Rune) && !l.has(LineFlag::Disabled))
        .filter(|l| !l.line.starts_with(BONDED_PREFIX))
    {
        let (key, target) = line_parts(&line.text());
        let Some(group) = grouped.get(&key) else {
            continue;
        };
        let Some(counts) = find_combination(group, &target, sockets) else {
            continue;
        };
        let added: usize = group
            .iter()
            .zip(&counts)
            .map(|(rune, &n)| n.saturating_sub(inferred.get(&rune.name).copied().unwrap_or(0)))
            .sum();
        if added > remaining {
            continue;
        }
        remaining -= added;
        for (rune, &n) in group.iter().zip(&counts).filter(|(_, n)| **n > 0) {
            let known = inferred.entry(rune.name.clone()).or_default();
            names.extend((*known..n).map(|_| rune.name.clone()));
            *known = (*known).max(n);
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::line_parts;

    #[test]
    fn splits_numbers_from_line() {
        let (key, values) = line_parts("Adds 7 to 11 Fire Damage");
        assert_eq!(key, "Adds # to # Fire Damage");
        assert_eq!(values, vec![7.0, 11.0]);
        let (key, values) = line_parts("+1.5% to Life");
        assert_eq!(key, "+#% to Life");
        assert_eq!(values, vec![1.5]);
        assert_eq!(line_parts("Has no numbers").1, vec![1.0]);
    }
}
