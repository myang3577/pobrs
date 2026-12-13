//! Base item lookup (`ResolveBaseCandidate` in `Item.lua` upstream).

use std::collections::HashSet;

use pob_data_gen::game_data::{BaseItemDef, GameDataBundle, WeaponStats as BaseWeapon};

use crate::item::{Item, WeaponStats};

/// Finds the base of an item.
///
/// A magic item has no base name, so the longest base name that its name contains wins. When
/// several bases share the name, the base id of the item wins, and then the base that best fits
/// the implicit lines, the requirements, and the weapon values of the item.
#[must_use]
pub fn find_base<'a>(data: &'a GameDataBundle, item: &Item) -> Option<&'a BaseItemDef> {
    let candidates: Vec<_> = data.bases_by_name(base_name(data, item)?).collect();
    if candidates.len() < 2 {
        return candidates.first().copied();
    }
    let saved = item.saved_base_id();
    candidates
        .iter()
        .find(|base| saved.is_some() && base.base_id.as_deref() == saved)
        .or_else(|| best_candidate(&candidates, item))
        .copied()
}

/// Whether `line` is a `Grants Skill` implicit of a base that the item can have
/// (`baseHasImplicitLine`). A range of the implicit matches any value.
pub(crate) fn is_base_skill_implicit(data: &GameDataBundle, item: &Item, line: &str) -> bool {
    let Some(name) = base_name(data, item) else {
        return false;
    };
    let key = match_key(line);
    data.bases_by_name(name)
        .flat_map(|base| base.implicit.iter().flat_map(|text| text.lines()))
        .filter(|implicit| implicit.starts_with("Grants Skill:"))
        .any(|implicit| implicit == line || match_key(implicit) == key)
}

fn base_name<'a>(data: &'a GameDataBundle, item: &'a Item) -> Option<&'a str> {
    let known = |name: &&str| data.base_by_name(name).is_some();
    let written = item.base_name.as_deref();
    variant_bases(item)
        .find(known)
        .or_else(|| written.filter(known))
        .or_else(|| written.and_then(without_suffix).filter(known))
        .or_else(|| data.longest_base_name_in(&item.name))
}

/// The active lines that belong to some variants only. A unique whose variants have different bases
/// has the base of each variant in such a line.
fn variant_bases(item: &Item) -> impl Iterator<Item = &str> {
    item.implicit_lines
        .iter()
        .chain(&item.explicit_lines)
        .filter(|line| {
            (line.variants.is_some() || line.versions.is_some()) && item.is_line_active(line)
        })
        .map(|line| line.line.as_str())
}

/// Removes the suffix of a base name such as `Shrine Sceptre (Purity of Fire)`. Older builds save
/// some shared base names with a suffix.
fn without_suffix(name: &str) -> Option<&str> {
    Some(name.strip_suffix(')')?.rsplit_once(" (")?.0)
}

/// Returns the candidate with the highest score. The first one wins a tie.
fn best_candidate<'c, 'a>(
    candidates: &'c [&'a BaseItemDef],
    item: &Item,
) -> Option<&'c &'a BaseItemDef> {
    let implicits: HashSet<String> = item
        .implicit_lines
        .iter()
        .filter(|line| item.is_line_active(line))
        .map(|line| match_key(&line.line))
        .collect();
    candidates
        .iter()
        .rev()
        .max_by_key(|base| (fit_score(base, item, &implicits), weapon_score(base, item)))
}

/// A matching implicit, level, or attribute adds 1. A missing implicit, a level that is too high,
/// or a different attribute subtracts 1.
fn fit_score(base: &BaseItemDef, item: &Item, implicits: &HashSet<String>) -> i32 {
    let mut score = 0;
    for line in base.implicit.iter().flat_map(|text| text.lines()) {
        score += sign(implicits.contains(&match_key(line)));
    }
    let required = &item.requirements;
    if required.level > 0 {
        score += match base.req_level.max(1).cmp(&required.level) {
            std::cmp::Ordering::Less => 0,
            std::cmp::Ordering::Equal => 1,
            std::cmp::Ordering::Greater => -1,
        };
    }
    for (reported, base_value) in [
        (required.strength, base.req_str),
        (required.dexterity, base.req_dex),
        (required.intelligence, base.req_int),
    ] {
        if reported > 0 {
            score += sign(reported == base_value);
        }
    }
    score
}

/// Counts the weapon values of the item that equal the base values. Local modifiers change the
/// values of an item, so this only breaks ties between bases that fit equally well.
fn weapon_score(base: &BaseItemDef, item: &Item) -> usize {
    base.weapon.as_ref().map_or(0, |weapon| {
        weapon_matches(weapon, &item.weapon)
            .into_iter()
            .filter(|&matches| matches)
            .count()
    })
}

fn weapon_matches(base: &BaseWeapon, item: &WeaponStats) -> [bool; 3] {
    let equal = |a: f64, b: f64| (a - b).abs() < 0.01;
    [
        item.attacks_per_second
            .is_some_and(|rate| equal(rate, base.attack_rate_base)),
        item.crit_chance
            .is_some_and(|chance| equal(chance, base.crit_chance_base)),
        item.physical
            .is_some_and(|(min, max)| equal(min, base.phys_min) && equal(max, base.phys_max)),
    ]
}

const fn sign(matches: bool) -> i32 {
    if matches { 1 } else { -1 }
}

/// Lowercase text with each number or `(min-max)` range replaced by `#`.
fn match_key(line: &str) -> String {
    let mut key = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(first) = rest.chars().next() {
        if let Some(len) = value_len(rest) {
            key.push('#');
            rest = &rest[len..];
        } else {
            key.extend(first.to_lowercase());
            rest = &rest[first.len_utf8()..];
        }
    }
    key
}

/// Byte length of the number or `(min-max)` range at the start of `text`.
fn value_len(text: &str) -> Option<usize> {
    let number = |c: char| c.is_ascii_digit() || c == '.';
    if text.starts_with(|c: char| c.is_ascii_digit()) {
        return Some(text.find(|c| !number(c)).unwrap_or(text.len()));
    }
    let (range, _) = text.strip_prefix('(')?.split_once(')')?;
    (range.starts_with(|c: char| c.is_ascii_digit() || c == '-')
        && range.chars().all(|c| number(c) || c == '-'))
    .then(|| range.len() + 2)
}
