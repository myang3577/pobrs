//! Build-wide augment limit warnings (CalcSetup.lua and Build.lua).

use std::collections::{BTreeMap, BTreeSet};

use pob_data_gen::game_data::RuneDef;

#[derive(Default)]
struct Limit<'a> {
    max: u32,
    count: u32,
    names: BTreeSet<&'a str>,
}

pub(in crate::calc::items) fn warnings(names: &[String], catalog: &[RuneDef]) -> Vec<String> {
    let mut limits = BTreeMap::new();
    for name in names {
        let Some(slot) = catalog
            .iter()
            .find(|rune| rune.name == *name)
            .and_then(|rune| rune.slots.first())
        else {
            continue;
        };
        let Some(max) = slot.limit else { continue };
        let group = slot.limit_id.as_deref().unwrap_or(name);
        let limit = limits.entry(group).or_insert_with(|| Limit {
            max,
            ..Limit::default()
        });
        limit.count += 1;
        limit.names.insert(name);
    }
    limits
        .into_values()
        .filter(|limit| limit.count > limit.max)
        .map(|limit| {
            let names = limit.names.into_iter().collect::<Vec<_>>().join(", ");
            format!("You are exceeding augment limit with: {names}")
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use pob_data_gen::game_data::parse_mod_runes;

    use super::warnings;

    #[test]
    fn augments_share_a_limit_across_names_and_can_match_the_limit() -> Result<(), String> {
        let catalog = parse_mod_runes(
            r#"
return {
    ["First Rune"] = {
        ["armour"] = {
            type = "Rune",
            limit = 1,
            limitId = "AncientAugment",
        },
    },
    ["Second Rune"] = {
        ["armour"] = {
            type = "Rune",
            limit = 1,
            limitId = "AncientAugment",
        },
    },
}
"#,
        )?;
        let names = ["Second Rune".to_owned(), "First Rune".to_owned()];
        assert_eq!(warnings(&names[..1], &catalog), Vec::<String>::new());
        assert_eq!(
            warnings(&names, &catalog),
            ["You are exceeding augment limit with: First Rune, Second Rune"]
        );
        assert_eq!(
            warnings(&[names[0].clone(), names[0].clone()], &catalog),
            ["You are exceeding augment limit with: Second Rune"]
        );
        Ok(())
    }
}
