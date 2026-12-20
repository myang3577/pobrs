//! Compares description order (`statOrder`) by relation, not by value. Each client patch
//! renumbers the descriptions, and pobrs only compares stat orders with each other.

use std::cmp::Ordering;
use std::collections::BTreeSet;

use serde_json::Value;

/// Returns `true` when both lists have the same length and rank their lines the same way,
/// ties included.
pub(super) fn same_line_ranks(extracted: &Value, upstream: &Value) -> bool {
    let (Some(ext), Some(up)) = (orders(extracted), orders(upstream)) else {
        return false;
    };
    ext.len() == up.len()
        && (0..ext.len()).all(|i| {
            (i + 1..ext.len()).all(|j| ext[i].total_cmp(&ext[j]) == up[i].total_cmp(&up[j]))
        })
}

/// Returns the IDs of rows that break the renumbering from upstream to extracted order values.
///
/// A valid renumbering maps each upstream value to one extracted value and never decreases. The
/// map is the heaviest consistent set of value pairs, weighted by the number of lines that use
/// each pair, so a row breaks it only when one of its pairs is outside that set. Rows that fail
/// [`same_line_ranks`] are not part of the map.
pub(super) fn renumbering_breaks<'a>(
    rows: impl IntoIterator<Item = (&'a str, &'a Value, &'a Value)>,
) -> BTreeSet<&'a str> {
    let mut lines: Vec<(f64, f64, &str)> = rows
        .into_iter()
        .filter(|(_, ext, up)| same_line_ranks(ext, up))
        .filter_map(|(id, ext, up)| Some((id, orders(ext)?, orders(up)?)))
        .flat_map(|(id, ext, up)| up.into_iter().zip(ext).map(move |(u, e)| (u, e, id)))
        .collect();
    // With equal upstream values sorted by decreasing extracted value, a non-decreasing chain
    // takes at most one extracted value for each upstream value.
    lines.sort_by(|a, b| a.0.total_cmp(&b.0).then(b.1.total_cmp(&a.1)));
    let mut pairs: Vec<Pair<'a>> = Vec::new();
    for (upstream, extracted, id) in lines {
        match pairs.last_mut() {
            Some(pair) if pair.same_values(upstream, extracted) => pair.ids.push(id),
            _ => pairs.push(Pair {
                upstream,
                extracted,
                ids: vec![id],
            }),
        }
    }
    let kept = heaviest_chain(&pairs);
    pairs
        .iter()
        .enumerate()
        .filter(|(index, _)| !kept.contains(index))
        .flat_map(|(_, pair)| pair.ids.iter().copied())
        .collect()
}

struct Pair<'a> {
    upstream: f64,
    extracted: f64,
    ids: Vec<&'a str>,
}

impl Pair<'_> {
    fn same_values(&self, upstream: f64, extracted: f64) -> bool {
        self.upstream.total_cmp(&upstream) == Ordering::Equal
            && self.extracted.total_cmp(&extracted) == Ordering::Equal
    }
}

/// Returns the indices of the heaviest chain of `pairs` with non-decreasing extracted values.
fn heaviest_chain(pairs: &[Pair<'_>]) -> BTreeSet<usize> {
    let mut weights = Vec::with_capacity(pairs.len());
    let mut previous = Vec::with_capacity(pairs.len());
    for (index, pair) in pairs.iter().enumerate() {
        let best = (0..index)
            .filter(|&before| pairs[before].extracted.total_cmp(&pair.extracted).is_le())
            .max_by_key(|&before| (weights[before], std::cmp::Reverse(before)));
        weights.push(pair.ids.len() + best.map_or(0, |before| weights[before]));
        previous.push(best);
    }
    let mut chain = BTreeSet::new();
    let mut next = (0..pairs.len()).max_by_key(|&index| (weights[index], std::cmp::Reverse(index)));
    while let Some(index) = next {
        chain.insert(index);
        next = previous[index];
    }
    chain
}

fn orders(value: &Value) -> Option<Vec<f64>> {
    value.as_array()?.iter().map(Value::as_f64).collect()
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn breaks<'a>(rows: &'a [(&str, Value, Value)]) -> Vec<&'a str> {
        renumbering_breaks(rows.iter().map(|(id, ext, up)| (*id, ext, up)))
            .into_iter()
            .collect()
    }

    #[test]
    fn uniform_shift_is_a_renumbering() {
        let rows = [
            ("A", json!([7.0, 9.0]), json!([10, 12])),
            ("B", json!([9.0]), json!([12])),
            ("C", json!([20.0, 20.0]), json!([25, 25])),
        ];
        assert!(rows.iter().all(|(_, ext, up)| same_line_ranks(ext, up)));
        assert_eq!(breaks(&rows), [] as [&str; 0]);
    }

    #[test]
    fn merged_upstream_values_are_a_renumbering() {
        let rows = [
            ("Frostbite", json!([368.0]), json!([393])),
            ("GhostCannons", json!([368.0]), json!([394])),
            ("Later", json!([369.0]), json!([395])),
        ];
        assert_eq!(breaks(&rows), [] as [&str; 0]);
    }

    #[test]
    fn swapped_line_order_breaks_the_row() {
        assert!(!same_line_ranks(&json!([5.0, 4.0]), &json!([4, 5])));
        assert!(!same_line_ranks(&json!([4.0, 4.0]), &json!([4, 5])));
        assert!(!same_line_ranks(&json!([4.0]), &json!([4, 5])));
    }

    #[test]
    fn one_upstream_value_to_two_values_breaks_the_minority_row() {
        let rows = [
            ("A", json!([1232.0]), json!([1230])),
            ("B", json!([1230.0]), json!([1230])),
            ("C", json!([1230.0]), json!([1230])),
        ];
        assert_eq!(breaks(&rows), ["A"]);
    }

    #[test]
    fn decreasing_map_breaks_the_moved_row() {
        let rows = [
            ("A", json!([10.0]), json!([10])),
            ("B", json!([30.0]), json!([20])),
            ("C", json!([20.0]), json!([30])),
            ("D", json!([40.0]), json!([40])),
            ("E", json!([20.0]), json!([30])),
        ];
        assert_eq!(breaks(&rows), ["B"]);
    }
}
