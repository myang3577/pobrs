//! Finds the variant of an item whose lines match a search.

use pob_build::VariantSlot;
use pob_format::search::SearchQuery;

use super::header::Header;
use super::lines::Draft;
use crate::views::items::crafting::controls::VariantSelector;

/// The choice of `selectors` that gives the item text `raw` a match of `query`. `names` are the
/// texts that each variant has. `None` when the shown variant matches or no other variant does.
#[must_use]
pub fn matching_variant(
    raw: &str,
    names: &[&str],
    selectors: &[VariantSelector],
    query: &SearchQuery,
) -> Option<(VariantSlot, u32)> {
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
    if query.matches_text(&now) {
        return None;
    }
    let common = draft.mods.iter().filter(|line| line.tags.is_empty());
    let common: Vec<&str> = common.map(|line| line.display.text.as_str()).collect();
    let is_version = |selector: &&VariantSelector| selector.slot == VariantSlot::Version;
    let version = selectors.iter().find(is_version);
    let version = version.and_then(|selector| selector.selected);
    let is_match = |slot, id, label: &str| {
        let own = draft.mods.iter();
        let own = own.filter(|line| line.tags.belongs_to(slot, id, version));
        let lines: Vec<&str> = names
            .iter()
            .copied()
            .chain([label])
            .chain(common.iter().copied())
            .chain(own.map(|line| line.display.text.as_str()))
            .collect();
        query.matches_text(&lines)
    };
    // Another version is only the choice when no variant of the shown one matches.
    let (versions, variants): (Vec<_>, Vec<_>) = selectors.iter().partition(is_version);
    variants.into_iter().chain(versions).find_map(|selector| {
        // The newest variant is the last one.
        let mut options = selector.options.iter().rev();
        let found = options.find(|option| {
            Some(option.id) != selector.selected
                && is_match(selector.slot, option.id, &option.label)
        });
        Some((selector.slot, found?.id))
    })
}
