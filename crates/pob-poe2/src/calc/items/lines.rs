//! Item wording that needs the item context, read here for the calculation.

use pob_core::mod_db::ModValue;

use crate::mod_parser::{ParseResult, parse_mod_with_source};

/// Parses a line that ends in ` per Socket filled` and scales its values by `sockets`.
///
/// Returns `None` when the line has another wording.
pub(super) fn parse_per_socket(line: &str, source: &str, sockets: u32) -> Option<ParseResult> {
    let stem = line.trim().strip_suffix(" per Socket filled")?;
    let mut result = parse_mod_with_source(stem, source);
    // Upstream keeps the socket multiplier of an enemy modifier unresolved, so the line adds
    // nothing for these mods.
    result.mods.retain(|m| m.name != "EnemyHitCritMultiplier");
    let count = f64::from(sockets);
    for m in &mut result.mods {
        if let ModValue::Number(n) = &mut m.value {
            *n *= count;
        }
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::parse_per_socket;
    use pob_core::mod_db::ModValue;

    #[test]
    fn per_socket_lines_scale_by_the_socket_count() {
        let result = parse_per_socket("+10 to Spirit per Socket filled", "Item:Test", 5);
        let values: Vec<_> = result
            .iter()
            .flat_map(|r| r.mods.iter().map(|m| m.value.clone()))
            .collect();
        assert_eq!(values, vec![ModValue::Number(50.0)]);
    }

    #[test]
    fn per_socket_enemy_crit_bonus_line_adds_nothing() {
        let line = "Hits against you have 20% reduced Critical Damage Bonus per Socket filled";
        let result = parse_per_socket(line, "Item:Test", 5);
        assert!(result.is_some_and(|r| r.mods.is_empty()));
    }
}
