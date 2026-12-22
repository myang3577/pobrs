//! Tests of the reminder text of chosen options on the committed `PoE` 1 Atlas: an option
//! shows its own reminder lines, which replace those of its node.

use pob_data_gen::tree::atlas::AtlasTreeData;
use pob_session::assets::AssetStore;
use pob_session::settings::bundled_data::development_data_dir;

use super::{AtlasCanvasData, CHOICE, TestResult, data};
use crate::tabs::tree::raster::art_cache::TreeArtCache;

/// Power Struggle, a choice node of which each option has a reminder line.
const POWER_STRUGGLE: u32 = 37_454;
/// The option of [`CHOICE`] with the Mirage line, which has no reminder line.
const MIRAGE: u32 = 8618;

#[test]
fn chosen_option_shows_its_reminder_text() -> TestResult {
    let data = data()?;
    let open = data
        .node_view(POWER_STRUGGLE, None)
        .ok_or("no Power Struggle node")?;
    assert_eq!(open.reminder_text, Vec::<String>::new());
    let cases = [
        (
            32_542,
            "(Non-resident Architects are those that can be killed to upgrade the Incursion room)",
        ),
        (
            54_543,
            "(Resident Architects are those that can be killed to change the Incursion room)",
        ),
    ];
    for (effect, reminder) in cases {
        let chosen = data
            .node_view(POWER_STRUGGLE, Some(effect))
            .ok_or("no Power Struggle node")?;
        assert_eq!(chosen.reminder_text, [reminder], "option {effect}");
    }
    Ok(())
}

/// The reminder lines of a node do not apply to a chosen option, as its stats do not.
#[test]
fn chosen_option_without_reminder_text_shows_none_of_its_node() -> TestResult {
    let mut tree = AtlasTreeData::from_path(&development_data_dir().join("atlas-poe1-3_30.json"))?;
    let node = tree
        .tree
        .nodes
        .iter_mut()
        .find(|node| node.id == CHOICE)
        .ok_or("no choice node")?;
    node.reminder_text = vec!["(A reminder of the node)".to_owned()];
    let data = AtlasCanvasData::new(&tree, &AssetStore::default(), &TreeArtCache::default())?;
    let open = data.node_view(CHOICE, None).ok_or("no choice node")?;
    assert_eq!(open.reminder_text, ["(A reminder of the node)"]);
    let chosen = data
        .node_view(CHOICE, Some(MIRAGE))
        .ok_or("no choice node")?;
    assert_eq!(chosen.reminder_text, Vec::<String>::new());
    Ok(())
}
