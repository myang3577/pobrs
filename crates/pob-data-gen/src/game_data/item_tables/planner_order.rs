//! The `PoE` 2 stat order of the unique modifier lines (`planner_mod_order`), which orders the
//! explicit lines of advanced copies of unique items (`uniqueModStatOrder` of `Classes/Item.lua`).

use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::affixes::SourceMod;
use crate::rule_tables::lua_number;

/// A modifier line as upstream keys it: lowercase ASCII, with spaces for line breaks.
fn line_key(line: &str) -> String {
    line.to_ascii_lowercase().replace('\n', " ")
}

/// `key` with each number replaced by `#`, then each range `(#-#)` or `(-#-#)` replaced by `#`,
/// as the Lua patterns `%d+%.?%d*` and `%(%-?#%-#%)` do.
fn normalized_key(key: &str) -> String {
    let mut numbers = String::with_capacity(key.len());
    let mut chars = key.chars().peekable();
    while let Some(ch) = chars.next() {
        if !ch.is_ascii_digit() {
            numbers.push(ch);
            continue;
        }
        while chars.next_if(char::is_ascii_digit).is_some() {}
        if chars.next_if_eq(&'.').is_some() {
            while chars.next_if(char::is_ascii_digit).is_some() {}
        }
        numbers.push('#');
    }
    let mut out = String::with_capacity(numbers.len());
    let mut rest = numbers.as_str();
    while let Some(start) = rest.find('(') {
        out.push_str(&rest[..start]);
        let tail = &rest[start..];
        if let Some(len) = ["(#-#)", "(-#-#)"]
            .into_iter()
            .find(|range| tail.starts_with(range))
            .map(str::len)
        {
            out.push('#');
            rest = &tail[len..];
        } else {
            out.push('(');
            rest = &tail[1..];
        }
    }
    out.push_str(rest);
    out
}

/// The lowest stat order of each line of `mods`, by exact and by normalized text.
pub(super) fn planner_mod_order<'a>(
    mods: impl IntoIterator<Item = (&'a String, &'a SourceMod)>,
) -> Result<Value, String> {
    let mut exact = BTreeMap::<String, f64>::new();
    let mut normalized = BTreeMap::<String, f64>::new();
    for (id, module) in mods {
        for (index, line) in module.lines.iter().enumerate() {
            let order = *module
                .stat_order
                .get(index)
                .ok_or_else(|| format!("modifier {id} has no stat order for line {line:?}"))?;
            let key = line_key(line);
            for (orders, key) in [(&mut normalized, normalized_key(&key)), (&mut exact, key)] {
                let lowest = orders.entry(key).or_insert(order);
                *lowest = lowest.min(order);
            }
        }
    }
    let encode = |orders: BTreeMap<String, f64>| -> Result<Value, String> {
        orders
            .into_iter()
            .map(|(key, order)| Ok((key, lua_number(order)?)))
            .collect::<Result<serde_json::Map<_, _>, String>>()
            .map(Value::Object)
    };
    Ok(json!({ "exact": encode(exact)?, "normalised": encode(normalized)? }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_numbers_and_ranges_as_the_lua_patterns_do() {
        assert_eq!(
            normalized_key("adds (1-2) to (3-4) fire"),
            "adds # to # fire"
        );
        assert_eq!(normalized_key("(-10-10)% to 1.5 and 2."), "#% to # and #");
        assert_eq!(normalized_key("(10) and (a-1)"), "(#) and (a-#)");
        assert_eq!(line_key("Grants Skill\nLevel 20"), "grants skill level 20");
    }
}
