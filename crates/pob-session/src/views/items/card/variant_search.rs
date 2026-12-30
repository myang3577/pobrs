//! Finds the variant of an item whose lines match a search.

use pob_build::VariantSlot;
use pob_format::search::SearchQuery;

use super::header::Header;
use super::lines::Draft;
use crate::views::items::crafting::controls::VariantSelector;

/// The choice of `selectors` that gives the item text `raw` a match of `search`. `names` are the
/// texts that each variant has, the name of the item first. `None` when the shown variant matches
/// or no other variant does. A variant with one line that has the whole search, without the words
/// of the name of the item, is a better match than words in several lines.
#[must_use]
pub fn matching_variant(
    raw: &str,
    names: &[&str],
    selectors: &[VariantSelector],
    search: &str,
) -> Option<(VariantSlot, u32)> {
    let query = SearchQuery::parse(search);
    if query.is_empty() {
        return None;
    }
    let title = names.first().copied().unwrap_or_default();
    let in_one_line = |lines: &[&str]| lines.iter().any(|line| query.matches_text(&[title, line]));
    let draft = Draft::parse(&Header::parse(raw));
    let shown = draft.shown_mods();
    let labels = selectors.iter().filter_map(|selector| {
        let mut options = selector.options.iter();
        let shown = options.find(|option| Some(option.id) == selector.selected)?;
        Some(shown.label.as_str())
    });
    let now: Vec<&str> = names
        .iter()
        .copied()
        .chain(labels)
        .chain(shown.iter().map(|line| line.text.as_str()))
        .collect();
    let shown_matches = query.matches_text(&now);
    if shown_matches && in_one_line(&now) {
        return None;
    }
    let common = draft.mods.iter().filter(|line| line.tags.is_empty());
    let common: Vec<&str> = common.map(|line| line.display.text.as_str()).collect();
    let is_version = |selector: &&VariantSelector| selector.slot == VariantSlot::Version;
    let version = selectors.iter().find(is_version);
    let version = version.and_then(|selector| selector.selected);
    let own_lines = |slot, id, label| -> Vec<&str> {
        let own = draft.mods.iter();
        let own = own.filter(|line| line.tags.belongs_to(slot, id, version));
        let own = own.map(|line| line.display.text.as_str());
        std::iter::once(label).chain(own).collect()
    };
    // Another version is only the choice when no variant of the shown one matches.
    let (versions, variants): (Vec<_>, Vec<_>) = selectors.iter().partition(is_version);
    let selectors: Vec<_> = variants.into_iter().chain(versions).collect();
    let find = |is_better: &dyn Fn(&str, &[&str]) -> bool| {
        selectors.iter().find_map(|selector| {
            // The newest variant is the last one.
            let options = selector.options.iter().rev();
            let mut others = options.filter(|option| Some(option.id) != selector.selected);
            let found = others.find(|option| {
                let own = own_lines(selector.slot, option.id, &option.label);
                let all = names.iter().chain(&common).chain(&own).copied();
                is_better(&option.label, &own) && query.matches_text(&all.collect::<Vec<_>>())
            });
            Some((selector.slot, found?.id))
        })
    };
    let name = search.trim();
    find(&|label, _| label.eq_ignore_ascii_case(name))
        .or_else(|| find(&|_, own| in_one_line(own)))
        .or_else(|| find(&|_, _| !shown_matches))
}

#[cfg(test)]
mod tests {
    use pob_build::VariantOption;

    use super::*;

    const RAW: &str = "Rarity: UNIQUE\nTwin Buckle\nLeather Belt\nVariant: Any\nVariant: Cold\n\
        Variant: Cold and Fire\nVariant: Ash\nSelected Variant: 1\nImplicits: 0\n\
        +5 to Fire Resistance\n10% increased Damage\n{variant:2}Gain Cold\n\
        {variant:3}Gain Cold and Fire\n{variant:4}Burn for more Fire Damage";

    /// The variant that `search` finds.
    fn found(search: &str) -> Option<u32> {
        let labels = ["Any", "Cold", "Cold and Fire", "Ash"].into_iter();
        let options = (1..).zip(labels).map(|(id, label)| VariantOption {
            id,
            label: label.to_owned(),
        });
        let selector = VariantSelector {
            slot: VariantSlot::Primary,
            label: String::new(),
            selected: Some(1),
            options: options.collect(),
        };
        matching_variant(RAW, &["Twin Buckle"], &[selector], search).map(|(_, id)| id)
    }

    #[test]
    fn a_line_with_the_whole_search_is_the_best_match() {
        assert_eq!(found(""), None);
        assert_eq!(found("fire resistance"), None);
        assert_eq!(
            found("twin damage"),
            None,
            "the shown variant has the words"
        );
        assert_eq!(found("fire damage"), Some(4));
        // The name of a variant is better than a later one that has the word too.
        assert_eq!(found("cold"), Some(2));
        assert_eq!(found("twin gain"), Some(3));
        assert_eq!(found("twin fire damage"), Some(4));
        assert_eq!(
            found("gain -fire"),
            None,
            "each variant has an excluded word"
        );
    }
}
