//! Effect of socketed items on rune lines (`Item.lua:1385-1620`, `:2140-2212`, and `:2205-2240`).
//!
//! Upstream rebuilds the rune lines of an item from the names of its socketed runes. When an item
//! lists no runes, it infers them from lines that were copied from the game. The effect of
//! socketed items then applies once, to the rebuilt lines.

pub mod character;
mod infer;

use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap};

use pob_data_gen::game_data::{BaseItemDef, GameDataBundle, RuneDef, RuneSlotMods};

use self::infer::{
    AugmentTypes, BONDED_PREFIX, SocketedEffects, add_values, augment_types, group_runes,
    infer_runes, line_parts,
};
use super::find_base;
use crate::item::{Item, LineFlag, ModLine, Rarity, apply_range};

/// Tolerance for comparing the effect factor with one.
const EPSILON: f64 = 1e-9;

/// The local unlock appears with either wording in saved item text.
pub(super) fn unlocks_other_idols(line: &str) -> bool {
    let line = line.trim();
    [
        "Idols socketed in this item gain the benefits of their Bonded modifiers",
        "Other Idols socketed in this item gain the benefits of their Bonded modifiers",
    ]
    .iter()
    .any(|wording| line.eq_ignore_ascii_case(wording))
}

/// Rune lines of one item and the factor that scales them.
pub(in crate::calc::items) struct RuneScaling {
    effects: SocketedEffects,
    /// Rune lines rebuilt from the rune tables. `None` keeps the lines of the item.
    rebuilt: Option<Vec<ModLine>>,
}

/// Active lines of an item that are not turned off (`Item.lua:2770`).
fn enabled_mod_lines(item: &Item) -> impl Iterator<Item = &ModLine> {
    item.active_lines()
        .into_iter()
        .filter(|line| !line.has(LineFlag::Disabled))
}

/// Item types that the lines of an item add (`Item.lua:1279-1280`): the override of
/// `This item gains bonuses from Socketed Items as though it was a <type>` and each type of
/// `... from Socketed Soul Cores as though it was also a <type>`. A later override replaces an
/// earlier one (`Item.lua:2780`). An item that acts as a `Shield` gets the bonuses of shields that
/// cannot parry, which are those of a tower shield.
fn item_types(base: &BaseItemDef, item: &Item) -> AugmentTypes {
    const OVERRIDE: &str = "this item gains bonuses from socketed items as though it was ";
    const SOUL_CORE: &str =
        "this item gains bonuses from socketed soul cores as though it was also ";
    // Upstream reads `a? ?(.+)`, so a leading `a` goes even when it starts the type.
    let named = |rest: &str| {
        let rest = rest.strip_prefix('a').unwrap_or(rest);
        rest.strip_prefix(' ').unwrap_or(rest).to_owned()
    };
    let is_shield = base.tags.iter().any(|tag| tag == "shield");
    let mut type_override = None;
    let mut soul_cores = Vec::new();
    for line in enabled_mod_lines(item) {
        let lower = line.text().to_lowercase();
        if let Some(rest) = lower.strip_prefix(OVERRIDE) {
            type_override = match named(rest).as_str() {
                "shield" => Some("tower shield".to_owned()),
                kind => Some(kind.to_owned()),
            };
        } else if let Some(rest) = lower.strip_prefix(SOUL_CORE) {
            // A shield already gets the bonuses of its own type.
            match named(rest).as_str() {
                "shield" if is_shield => {}
                "shield" => soul_cores.push("tower shield".to_owned()),
                kind => soul_cores.push(kind.to_owned()),
            }
        }
    }
    augment_types(base, type_override, soul_cores)
}

/// The only augment kind that the sockets of an item take (`SocketedSoulCoresOnly` and
/// `SocketedRunesOnly`). The soul core rule wins.
fn only_kind(item: &Item) -> Option<&'static str> {
    let lines: Vec<String> = enabled_mod_lines(item)
        .map(|line| line.text().to_lowercase())
        .collect();
    let has = |text: &str| lines.iter().any(|line| line.trim() == text);
    if has("only soul cores can be socketed in this item") {
        Some("SoulCore")
    } else if has("only runes can be socketed in this item") {
        Some("Rune")
    } else {
        None
    }
}

/// Returns the runes and soul cores that the socket selector offers for an item
/// (`GetValidRunesForItem`).
///
/// A rune fits when one of its slots matches the broad or specific type of the base, a type
/// override, or a soul core type of the item. That slot must also allow the item: the augment
/// kind of a runes-only or soul-cores-only item, `canSocketInUniqueItems` for a unique or relic
/// item, and `canSocketInJewellery` for a ring, amulet, or belt.
#[must_use]
pub fn compatible_runes<'a>(item: &Item, data: &'a GameDataBundle) -> Vec<&'a RuneDef> {
    let Some(base) = find_base(data, item) else {
        return Vec::new();
    };
    let types = item_types(base, item);
    let only = only_kind(item);
    let unique = matches!(item.rarity, Rarity::Unique | Rarity::Relic);
    let jewelry = matches!(base.item_type.as_str(), "Ring" | "Amulet" | "Belt");
    let allows = |slot: &RuneSlotMods| {
        only.is_none_or(|kind| slot.kind == kind)
            && (!unique || slot.can_socket_in_unique_items)
            && (!jewelry || slot.can_socket_in_jewelry)
    };
    data.runes
        .iter()
        .filter(|rune| types.slots(rune).any(allows))
        .collect()
}

/// Returns the tags of the modifiers that the influence runes of an item allow
/// (`data.runeInfluences`).
#[must_use]
pub fn rune_influences(item: &Item, base: &BaseItemDef) -> &'static [&'static str] {
    item_types(base, item).influences()
}

/// Returns one entry per rune socket, with `None` for an empty socket.
/// Explicit names take precedence over inferred runes, even if absent from the catalog.
///
/// Upstream `UpdateRuneControls` resets a name that is not in the valid rune list of the item to
/// `None`. This function keeps the name, including a known rune that does not fit the slot. The
/// calculation adds no lines for such a socket.
#[must_use]
pub fn resolved_runes(item: &Item, data: &GameDataBundle) -> Vec<Option<String>> {
    let sockets = usize::try_from(item.sockets).unwrap_or(0);
    if sockets == 0 {
        return Vec::new();
    }
    let types = find_base(data, item).map(|base| item_types(base, item));
    let effects = SocketedEffects::of_item(item);
    let names = rune_names(item, data, types.as_ref(), &effects);
    let mut resolved: Vec<_> = names
        .iter()
        .take(sockets)
        .map(|name| (name != "None").then(|| name.clone()))
        .collect();
    resolved.resize(sockets, None);
    resolved
}

fn rune_names<'a>(
    item: &'a Item,
    data: &GameDataBundle,
    types: Option<&AugmentTypes>,
    effects: &SocketedEffects,
) -> Cow<'a, [String]> {
    if !item.runes.is_empty() {
        return Cow::Borrowed(&item.runes);
    }
    types.map_or(Cow::Borrowed(&[]), |types| {
        Cow::Owned(infer_runes(item, &group_runes(data, types, effects)))
    })
}

/// Whether a rune line takes a percentage of another stat, like `equal to 26% of maximum Energy
/// Shield`.
fn is_percent_of_stat(line: &str) -> bool {
    line.split_once(" equal to ")
        .is_some_and(|(_, rest)| rest.split_once("% of ").is_some())
}

/// Formats a sum of rune values like Lua does.
fn format_number(value: f64) -> String {
    if (value - value.round()).abs() < EPSILON {
        format!("{value:.0}")
    } else {
        value.to_string()
    }
}

/// Puts `values` into the number positions of `line`.
fn replace_numbers(line: &str, values: &[f64]) -> String {
    let mut out = String::new();
    let mut index = 0;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if !c.is_ascii_digit() {
            out.push(c);
            continue;
        }
        if chars.peek() == Some(&'.') {
            chars.next();
        }
        while chars.next_if(char::is_ascii_digit).is_some() {}
        out.push_str(&format_number(values.get(index).copied().unwrap_or(0.0)));
        index += 1;
    }
    out
}

/// One rebuilt line. Lines of the same stat add up (`UpdateRunes`).
struct Rebuilt {
    key: (String, String, bool),
    /// Stat order of the first line. It sets the position of the line (`Item.lua:2304`).
    order: f64,
    kind: String,
    template: String,
    values: Vec<f64>,
}

fn rebuild_lines(
    names: &[String],
    item: &Item,
    types: &AugmentTypes,
    data: &GameDataBundle,
) -> Vec<ModLine> {
    let mut disabled = disabled_counts(item);
    let mut sources = text_rune_sources(item);
    let mut rebuilt: Vec<Rebuilt> = Vec::new();
    let sockets = usize::try_from(item.listed_sockets()).unwrap_or(0);
    for name in names.iter().take(sockets).filter(|n| *n != "None") {
        let Some(rune) = data.runes.iter().find(|r| &r.name == name) else {
            continue;
        };
        for slot in types.slots(rune) {
            let order = |orders: &[f64], index: usize| orders.get(index).copied().unwrap_or(0.0);
            let unlock_source = slot.lines.iter().any(|line| unlocks_other_idols(line));
            let normal = slot
                .lines
                .iter()
                .cloned()
                .enumerate()
                .map(|(i, line)| (line, order(&slot.stat_order, i), false));
            let bonded = (slot.bonded.iter().enumerate()).map(|(i, line)| {
                let order = order(&slot.bonded_stat_order, i);
                (format!("{BONDED_PREFIX}{line}"), order, unlock_source)
            });
            for (line, order, unlock_source) in normal.chain(bonded) {
                let (stripped, values) = line_parts(&line);
                let key = (slot.kind.clone(), stripped, unlock_source);
                if let Some(existing) = rebuilt.iter_mut().find(|r| r.key == key) {
                    existing.values = add_values(&existing.values, &values);
                } else {
                    // After the lines with the same or a lower order.
                    let at = rebuilt.partition_point(|other| other.order <= order);
                    rebuilt.insert(
                        at,
                        Rebuilt {
                            kind: slot.kind.clone(),
                            key,
                            order,
                            template: line,
                            values,
                        },
                    );
                }
            }
        }
    }
    rebuilt
        .into_iter()
        .map(|r| {
            let mut flags = BTreeSet::from([LineFlag::Rune]);
            let line = replace_numbers(&r.template, &r.values);
            // Upstream keeps one rebuilt line off for each rune line the user turned off.
            if let Some(count) = disabled.get_mut(&line_parts(&line).0).filter(|n| **n > 0) {
                *count -= 1;
                flags.insert(LineFlag::Disabled);
            }
            // A rebuilt line stands for the rune line of the text with the same stripped text.
            let key = line_parts(&line).0;
            let source = sources
                .iter()
                .position(|(text, _)| *text == key)
                .map(|at| sources.remove(at).1);
            ModLine {
                line,
                flags,
                augment_kind: Some(r.kind),
                from_idol_unlock_source: r.key.2,
                source,
                ..ModLine::default()
            }
        })
        .collect()
}

/// The stripped text of each rune line of the item text, with its index in the text.
fn text_rune_sources(item: &Item) -> Vec<(String, usize)> {
    item.active_lines()
        .into_iter()
        .filter(|l| l.has(LineFlag::Rune))
        .filter_map(|l| Some((line_parts(&l.text()).0, l.source?)))
        .collect()
}

/// Number of rune lines the user turned off, by stripped text.
fn disabled_counts(item: &Item) -> HashMap<String, usize> {
    let mut counts = HashMap::new();
    for line in item
        .active_lines()
        .into_iter()
        .filter(|l| l.has(LineFlag::Rune) && l.has(LineFlag::Disabled))
    {
        *counts.entry(line_parts(&line.text()).0).or_default() += 1;
    }
    counts
}

/// Rebuilds the rune section before loading legacy rolls, as upstream does during `ParseRaw`.
pub(crate) fn prepare_saved_rune_lines(item: &mut Item, data: Option<&GameDataBundle>) {
    let rebuilt = data.and_then(|data| {
        let base = find_base(data, item)?;
        if item.listed_sockets() == 0 || (item.runes.is_empty() && item.rune_lines.is_empty()) {
            return None;
        }
        RuneScaling::new(item, Some((base, data))).rebuilt
    });
    if let Some(rebuilt) = rebuilt {
        item.rune_lines = rebuilt;
    }
}

impl RuneScaling {
    /// Reads the effect of socketed items and rebuilds the rune lines.
    ///
    /// Without a `base` and game data, the lines of the item stay as they are.
    pub(in crate::calc::items) fn new(
        item: &Item,
        matching: Option<(&BaseItemDef, &GameDataBundle)>,
    ) -> Self {
        let effects = SocketedEffects::of_item(item);
        let rebuilt = matching
            .filter(|(_, data)| !data.runes.is_empty())
            .and_then(|(base, data)| {
                let types = item_types(base, item);
                let names = rune_names(item, data, Some(&types), &effects);
                let rebuild = !names.is_empty()
                    && (item.runes.is_empty()
                        || names
                            .iter()
                            .all(|n| n == "None" || data.runes.iter().any(|r| &r.name == n)));
                rebuild.then(|| rebuild_lines(&names, item, &types, data))
            });
        Self { effects, rebuilt }
    }

    /// Returns the lines to apply: the active lines, with rebuilt rune lines in place of the
    /// rune lines of the item.
    pub(in crate::calc::items) fn lines<'a>(&'a self, item: &'a Item) -> Vec<&'a ModLine> {
        let active = item.active_lines();
        let Some(rebuilt) = &self.rebuilt else {
            return active;
        };
        let is_enchant = |l: &ModLine| item.enchant_lines.iter().any(|e| std::ptr::eq(e, l));
        let leading = active.iter().take_while(|l| is_enchant(l)).count();
        let mut lines: Vec<&ModLine> = active
            .into_iter()
            .filter(|l| !l.has(LineFlag::Rune))
            .collect();
        let at = leading.min(lines.len());
        lines.splice(at..at, rebuilt.iter());
        lines
    }

    /// Returns the active rune lines: the rebuilt ones, else those of the item (upstream
    /// `runeModLines`). Upstream does not keep the bonded lines of an item that it cannot
    /// rebuild (`Item.lua:1193-1197`).
    pub(in crate::calc::items) fn rune_lines<'a>(&'a self, item: &'a Item) -> Vec<&'a ModLine> {
        match &self.rebuilt {
            Some(rebuilt) => rebuilt.iter().collect(),
            None => (item.rune_lines.iter())
                .filter(|line| item.is_line_active(line))
                .collect(),
        }
    }

    /// The factor of the effect of socketed items on the shown values of a rune line. `None` for
    /// other lines and without an effect (`ApplySocketedRuneDisplayScalars`).
    fn display_scalar(&self, line: &ModLine) -> Option<f64> {
        let factor = 1.0 + self.effects.modifier(line.augment_kind.as_deref());
        (line.has(LineFlag::Rune)
            && !line.has(LineFlag::Unscalable)
            && (factor - 1.0).abs() > EPSILON)
            .then_some(factor)
    }

    /// Text of one line as the item tooltip of upstream shows it. A rune line scales with the
    /// effect of socketed items of its type, also in the percentage of `equal to N% of <stat>`
    /// (`itemLib.formatModLine`).
    pub(in crate::calc::items) fn shown_text(&self, line: &ModLine) -> String {
        match self.display_scalar(line) {
            Some(factor) => apply_range(&line.line, line.range.unwrap_or(0.5), factor),
            None => line.text(),
        }
    }

    /// [`Self::shown_text`] of a line that has a roll, that `parses`, or that scales. Another
    /// line keeps its text: upstream gives a line the default roll only when it parses
    /// (`Item.lua:1367`).
    pub(in crate::calc::items) fn display_text(&self, line: &ModLine, parses: bool) -> String {
        if parses || line.range.is_some() || self.display_scalar(line).is_some() {
            self.shown_text(line)
        } else {
            line.line.clone()
        }
    }

    /// Effect of socketed items that scales a second copy of a parsed percent-of-stat rune
    /// modifier. Other lines have no second copy (`0.0`).
    pub(in crate::calc::items) fn mod_scale(&self, line: &ModLine) -> f64 {
        if line.has(LineFlag::Rune)
            && !line.has(LineFlag::Unscalable)
            && is_percent_of_stat(&line.line)
        {
            self.effects.modifier(line.augment_kind.as_deref())
        } else {
            0.0
        }
    }

    /// Text of one line. Rune lines scale with the effect of socketed items of their type.
    /// Lines of the form `equal to N% of <stat>` keep their percentage: upstream scales the mod
    /// value of one, not the percentage in the stat tag (`ModStore.lua:82`).
    pub(in crate::calc::items) fn line_text(&self, line: &ModLine) -> String {
        let factor = 1.0 + self.effects.modifier(line.augment_kind.as_deref());
        if line.has(LineFlag::Rune)
            && !line.has(LineFlag::Unscalable)
            && !is_percent_of_stat(&line.line)
            && (factor - 1.0).abs() > EPSILON
        {
            apply_range(&line.line, line.range.unwrap_or(0.5), factor)
        } else {
            line.text()
        }
    }
}
