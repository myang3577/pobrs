//! Tags that read item and socket facts: `ItemCondition` and `SocketedIn`.

use std::iter;

use super::config::{EvalConfig, ItemInfo};
use super::store::ModStore;
use super::tags::{ItemConditionTag, ItemScope, SocketSpec, SocketedInTag};

/// Name that swaps an item with the item in the other slot of the pair.
const KALANDRAS_TOUCH: &str = "Kalandra's Touch";

/// Upper-cases the first letter of each word and trims, like `PoB` does for `itemSlot`.
fn normalize_slot(slot: &str) -> String {
    let lower = slot.to_lowercase();
    let mut out = String::with_capacity(lower.len());
    let mut in_word = false;
    for c in lower.chars() {
        if !in_word && c.is_ascii_lowercase() {
            out.push(c.to_ascii_uppercase());
            in_word = true;
        } else {
            in_word &= c.is_ascii_alphanumeric();
            out.push(c);
        }
    }
    out.trim().to_owned()
}

/// Returns the slot that pairs with `slot` (`Ring 1` and `Ring 2`).
fn other_slot(slot: &str) -> String {
    match slot.strip_suffix('1') {
        Some(stem) => format!("{stem}2"),
        None => match slot.strip_suffix('2') {
            Some(stem) => format!("{stem}1"),
            None => slot.to_owned(),
        },
    }
}

/// Returns the items of the first store in the chain of `ctx` that has items.
fn actor_items(ctx: &dyn ModStore) -> Option<&std::collections::HashMap<String, ItemInfo>> {
    iter::successors(Some(ctx), |s| s.state().parent)
        .map(|s| &s.state().items)
        .find(|items| !items.is_empty())
}

fn is_kalandras(item: &ItemInfo) -> bool {
    item.name.contains(KALANDRAS_TOUCH)
}

/// Selects the `(slot, item)` pairs that a tag checks.
fn select_items<'a>(
    ctx: &'a dyn ModStore,
    tag: &ItemConditionTag,
    slot: &str,
    cfg: &'a EvalConfig,
) -> Vec<(String, &'a ItemInfo)> {
    let list = actor_items(ctx);
    if tag.scope == ItemScope::All {
        return list
            .into_iter()
            .flatten()
            .map(|(name, item)| (name.clone(), item))
            .collect();
    }
    let get = |name: &str| list.and_then(|items| items.get(name));
    if tag.scope == ItemScope::BothSlots {
        let (first, second) = (format!("{slot} 1"), format!("{slot} 2"));
        let (mut one, mut two) = (get(&first), get(&second));
        if one.is_some_and(is_kalandras) {
            one = two;
        }
        if two.is_some_and(is_kalandras) {
            two = one;
        }
        return match (one, two) {
            (Some(one), Some(two)) => vec![(first, one), (second, two)],
            _ => Vec::new(),
        };
    }
    let mut item = get(slot).or(cfg.item.as_ref());
    if item.is_some_and(is_kalandras) {
        item = get(&other_slot(slot));
    }
    item.or(cfg.item.as_ref())
        .map(|item| (slot.to_owned(), item))
        .into_iter()
        .collect()
}

/// Exclusion patterns (`data.itemTagSpecialExclusionPattern["life"]` in `Data.lua`) for lines
/// that mention `"life"` without being a life modifier on the item slot.
fn is_excluded_life_line(slot: &str, lower_line: &str) -> bool {
    let patterns: &[&str] = match slot.to_lowercase().as_str() {
        "amulet" => &[
            "lower life on hit",
            "spectres' life",
            "when on full life",
            "when on low life",
            "^allocates",
        ],
        "body armour" => &[
            "life as physical damage",
            "life as extra maximum energy shield",
            "maximum life as fire damage",
            "while on full life",
            "while you are on full life",
            "when on full life",
            "when on low life",
            "^socketed gems are supported by level",
            "^allocates",
            "void spawns' life",
        ],
        "boots" => &[
            "enemy's life",
            "^enemies cannot leech life",
            "their life as chaos damage",
            "when on full life",
            "when on low life",
            "^allocates",
        ],
        "belt" => &[
            "life as extra maximum energy shield",
            "life recovery from flasks is applied to nearby allies",
            "life flasks gain",
            "when on full life",
            "when on low life",
            "^allocates",
        ],
        "gloves" => &[
            "maximum life as physical damage",
            "traps cost life",
            "when on full life",
            "when on low life",
            "^allocates",
        ],
        "helmet" => &[
            "recouped as life",
            "life when you suppress",
            "leech when on low life",
            "while no life is reserved",
            "^socketed gems are supported by level",
            "when on full life",
            "when on low life",
            "^allocates",
        ],
        "ring 1" | "ring 2" => &[
            "energy shield instead of life",
            "increased damage while leeching life",
            "when on full life",
            "when on low life",
            "^allocates",
        ],
        "weapon 1" => &[
            "^socketed gems are supported by level",
            "maximum life as chaos damage",
            "total maximum life and energy shield as fire damage",
            "life as physical damage",
            "maximum life as fire damage",
            "when on full life",
            "when on low life",
            "^allocates",
        ],
        "weapon 2" => &[
            "maximum life as chaos damage",
            "^socketed gems cost and reserve life",
            "increased damage while leeching life",
            "life as physical damage",
            "maximum life as fire damage",
            "when on full life",
            "when on low life",
            "^allocates",
        ],
        _ => return false,
    };
    patterns.iter().any(|pat| matches_pattern(lower_line, pat))
}

/// Lines that count as a `"life"` modifier on a body armour without the word
/// (`data.itemTagSpecial["life"]["body armour"]` in `Data.lua`): keystones and "Cannot Leech".
fn is_special_life_line(slot: &str, lower_line: &str) -> bool {
    const BODY_ARMOUR: [&str; 8] = [
        "blood magic",
        "eternal youth",
        "ghost reaver",
        "mind over matter",
        "the agnostic",
        "vaal pact",
        "zealot's oath",
        "^cannot leech$",
    ];
    slot.eq_ignore_ascii_case("body armour")
        && BODY_ARMOUR
            .iter()
            .any(|pat| matches_pattern(lower_line, pat))
}

/// Matches a Lua pattern of the tables above: plain text, optionally anchored by `^` and `$`.
fn matches_pattern(lower_line: &str, pattern: &str) -> bool {
    match (pattern.strip_prefix('^'), pattern.strip_suffix('$')) {
        (Some(start), _) => start
            .strip_suffix('$')
            .map_or_else(|| lower_line.starts_with(start), |all| lower_line == all),
        (None, Some(end)) => lower_line.ends_with(end),
        (None, None) => lower_line.contains(pattern),
    }
}

/// Searches modifier lines (`Item:FindModifierSubstring`), applying the `life` slot exclusion
/// patterns from `data.itemTagSpecialExclusionPattern` and the special lines of
/// `data.itemTagSpecial`.
fn has_modifier(item: &ItemInfo, slot: &str, search: &str) -> bool {
    let search = search.to_lowercase();
    let needle = search.replace("explicit ", "");
    let explicit_only = needle != search;
    let modifier = format!("{needle} modifier");
    let other = (!explicit_only).then_some(&item.other_lines);
    item.explicit_lines
        .iter()
        .chain(other.into_iter().flatten())
        .map(|line| line.to_lowercase())
        .any(|line| {
            let found = line.contains(&needle)
                && !line.contains(&modifier)
                && !(needle == "life" && is_excluded_life_line(slot, &line));
            found || (needle == "life" && is_special_life_line(slot, &line))
        })
}

/// Collects the result of each check of the tag for one item.
fn item_checks(
    tag: &ItemConditionTag,
    slot: &str,
    (item_slot, item): (&str, &ItemInfo),
    out: &mut Vec<bool>,
) {
    let skip_type =
        tag.scope == ItemScope::All && matches!(item.item_type.as_str(), "Jewel" | "Graft");
    let searchable = (!skip_type && item_slot != slot) || !tag.exclude_self;
    if let Some(search) = tag.search_cond.as_deref().filter(|_| searchable) {
        out.push(has_modifier(item, item_slot, search));
    }
    out.extend(tag.rarity_cond.as_ref().map(|r| item.rarity == *r));
    // Upstream tests `if tag.corruptedCond`, so a `false` condition is skipped, not checked.
    out.extend(tag.corrupted_cond.filter(|c| *c).map(|_| item.corrupted));
    out.extend(tag.shaper_cond.filter(|c| *c).map(|_| item.shaper));
    out.extend(tag.elder_cond.filter(|c| *c).map(|_| item.elder));
    out.extend(
        tag.name_cond
            .as_ref()
            .map(|n| item.name.to_lowercase() == n.to_lowercase()),
    );
}

/// Checks `ItemCondition`.
pub(crate) fn item_condition(ctx: &dyn ModStore, tag: &ItemConditionTag, cfg: &EvalConfig) -> bool {
    let slot = normalize_slot(&tag.item_slot);
    let items = select_items(ctx, tag, &slot, cfg);
    let mut checks = Vec::new();
    for (item_slot, item) in &items {
        item_checks(tag, &slot, (item_slot, item), &mut checks);
    }
    let all_match = checks.iter().all(|check| *check != tag.neg);
    all_match && (!items.is_empty() || tag.neg)
}

/// Returns the number of gems of the tag's socket color in the item.
fn color_count(color: Option<&str>, cfg: &EvalConfig) -> u32 {
    match color {
        Some("R") => cfg.socket.strength_gems,
        Some("G") => cfg.socket.dexterity_gems,
        Some("B") => cfg.socket.intelligence_gems,
        _ => 0,
    }
}

/// Checks the `sockets` rule. Returns `None` when the tag rejects the modifier outright.
fn sockets_match(tag: &SocketedInTag, spec: &SocketSpec, cfg: &EvalConfig) -> Option<bool> {
    let count = color_count(tag.socket_color.as_deref(), cfg);
    match spec {
        SocketSpec::All => {
            let socket = &cfg.socket;
            let total = socket.intelligence_gems + socket.dexterity_gems + socket.strength_gems;
            Some(total == count && total > 0)
        }
        SocketSpec::Numbers(list) => cfg.socket.number.map(|n| list.contains(&n)),
        SocketSpec::Fewer(limit) => Some(count < *limit),
    }
}

/// Checks `SocketedIn`.
pub(crate) fn socketed_in(tag: &SocketedInTag, cfg: &EvalConfig) -> bool {
    if tag.slot_name.is_none() && tag.keyword.is_none() && tag.socket_color.is_none() {
        return false;
    }
    let mut results = Vec::new();
    if let Some(slot) = &tag.slot_name {
        results.push(cfg.slot_name.as_ref() == Some(slot));
    }
    if let Some(keyword) = &tag.keyword {
        results.push(cfg.gem_keywords.contains(keyword));
    } else if let Some(color) = &tag.socket_color
        && tag.sockets != Some(SocketSpec::All)
    {
        results.push(cfg.socket.color.as_ref() == Some(color));
    }
    if let Some(spec) = &tag.sockets {
        let Some(matched) = sockets_match(tag, spec, cfg) else {
            return false;
        };
        results.push(matched);
    }
    results.iter().all(|matched| *matched != tag.neg)
}
