//! Ports the value rules produced by upstream ModScalability.lua.

use std::collections::{BTreeMap, HashMap};

use pob_core::Game;
use pob_game_files::DatTable;
use serde::Serialize;

use crate::extract::descriptions::csd::{StatDescriptorTable, Variant};
use crate::extract::tables::{col_bool, col_str};

#[derive(Clone, Serialize)]
pub(super) struct Rule {
    scalable: bool,
    formats: Vec<String>,
}

impl Rule {
    pub(super) fn first_format(&self) -> Option<&str> {
        self.formats.first().map(String::as_str)
    }
}

pub(super) fn describe(
    table: &StatDescriptorTable,
    stats: &DatTable,
) -> Result<BTreeMap<String, Vec<Rule>>, String> {
    let mut flags = HashMap::with_capacity(stats.row_count());
    for row in stats.rows() {
        flags
            .entry(col_str(row, "Id")?)
            .or_insert(col_bool(row, "IsScalable")?);
    }
    let stat_index: BTreeMap<_, _> = table.by_stat.iter().collect();
    let mut rules = BTreeMap::<String, Vec<Rule>>::new();
    for &index in stat_index.values() {
        let descriptor = &table.descriptors[*index];
        let scalable: Vec<_> = descriptor
            .stats
            .iter()
            .map(|id| flags.get(id).copied().unwrap_or(false))
            .collect();
        for variant in &descriptor.variants {
            let (line, values, formats) = describe_variant(variant, &scalable);
            if table.game == Game::Poe1 && line.starts_with("DNT") {
                continue;
            }
            rules
                .entry(line)
                .and_modify(|current| prefer_fewer_formats(current, &values, &formats))
                .or_insert(values);
        }
    }
    Ok(rules)
}

fn prefer_fewer_formats(current: &mut [Rule], values: &[Rule], formats: &[Vec<String>]) {
    for (i, (prior, value)) in current.iter_mut().zip(values).enumerate() {
        if prior.formats.len() > formats.get(i).map_or(0, Vec::len) {
            prior.clone_from(value);
        }
    }
}

fn describe_variant(variant: &Variant, scalable: &[bool]) -> (String, Vec<Rule>, Vec<Vec<String>>) {
    let mut formats = vec![Vec::new(); scalable.len()];
    for op in &variant.ops {
        if let Some(index) = op.stat_index.and_then(|index| index.checked_sub(1))
            && let Some(values) = formats.get_mut(index)
        {
            values.push(op.key.clone());
        }
    }
    let mut line = String::with_capacity(variant.text.len());
    let mut rules = Vec::new();
    let mut remaining = variant.text.as_str();
    while let Some((literal, placeholder)) = remaining.split_once('{') {
        let Some((body, tail)) = placeholder.split_once('}') else {
            break;
        };
        line.push_str(literal.strip_suffix(['+', '-']).unwrap_or(literal));
        line.push('#');
        let index = body
            .bytes()
            .find(u8::is_ascii_digit)
            .map_or(0, |digit| usize::from(digit - b'0'));
        rules.push(Rule {
            scalable: scalable.get(index).copied().unwrap_or(false),
            formats: formats.get(index).cloned().unwrap_or_default(),
        });
        remaining = tail;
    }
    line.push_str(remaining);
    (
        line.replace("\\n", "\n").replace("\\b", "\u{8}"),
        rules,
        formats,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extract::descriptions::csd::SpecialOp;

    #[test]
    fn orders_value_rules_by_the_wording_placeholders() {
        let variant = Variant {
            limits: Vec::new(),
            text: "Lose -{1} Life and +{0:d} Mana".to_owned(),
            ops: vec![SpecialOp {
                key: "negate".to_owned(),
                stat_index: Some(2),
            }],
            gem_quality: false,
            reminder_ids: Vec::new(),
        };
        let (line, rules, _) = describe_variant(&variant, &[false, true]);
        assert_eq!(line, "Lose # Life and # Mana");
        assert!(rules[0].scalable);
        assert_eq!(rules[0].formats, ["negate"]);
        assert!(!rules[1].scalable);
        assert_eq!(rules[1].formats, Vec::<String>::new());
    }
}
