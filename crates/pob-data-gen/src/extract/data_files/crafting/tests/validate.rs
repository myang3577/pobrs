use std::collections::BTreeSet;

use super::super::validate::check_essence;
use crate::crafting::{EssenceDef, EssenceOutcome, EssenceUse};

fn essence(base_id: &str, item_classes: &[&str]) -> EssenceDef {
    EssenceDef {
        base_id: base_id.to_owned(),
        name: "Essence".to_owned(),
        usage: EssenceUse::ReplaceOnRare,
        max_mod_level: None,
        outcomes: vec![EssenceOutcome {
            item_classes: item_classes.iter().map(|&class| class.to_owned()).collect(),
            mods: vec![("Life".to_owned(), 1)],
            only_spawnable: false,
        }],
    }
}

#[test]
fn only_listed_essences_can_lack_a_bundle_affix() {
    let listed = "Metadata/Items/Currency/CurrencyVerisiumAlloy1";
    let (with, without) = (BTreeSet::from(["Life"]), BTreeSet::new());
    assert_eq!(check_essence(&essence("New", &["Rings"]), &with), Ok(None));
    assert!(check_essence(&essence("New", &["Rings"]), &without).is_err());
    assert!(check_essence(&essence(listed, &["Rings"]), &without).is_ok_and(|r| r.is_some()));
    // An exception that is no longer necessary fails, as does an outcome for no item.
    assert!(check_essence(&essence(listed, &["Rings"]), &with).is_err());
    assert!(check_essence(&essence("New", &[]), &with).is_err());
}
