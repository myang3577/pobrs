//! Jewel comparisons on a refunded socket with an Undying Hate still in the spec.

use pob_build::{CancelToken, ComparePowerCategories, ComparedItemPlace, WorkProgress};
use pob_core::Game;
use pob_core::build_xml::{BuildDocument, RawItem};

use crate::{TestResult, corpus};

#[test]
fn comparing_a_ruby_in_refunded_socket_does_not_add_undying_hate_conquests() -> TestResult {
    let Some(mut state) = corpus::build(Game::Poe2, "pobbin_RPEDNm2Cy5Vy")? else {
        return Ok(());
    };
    let socket = 26196;
    let mut compared = BuildDocument::parse(&state.export_build_xml()?)?;
    let spec = compared.specs.first_mut().ok_or("missing spec")?;
    let id = *spec.sockets.get(&socket).ok_or("missing Undying Hate")?;
    let item = compared
        .items
        .iter_mut()
        .find(|item| item.id == id)
        .ok_or("missing jewel")?;
    assert!(item.text.contains("Undying Hate"));
    *item = RawItem {
        text: "Rarity: RARE\nPlain Stone\nRuby\nImplicits: 0".to_owned(),
        ..item.clone()
    };
    assert!(!state.toggle_passive_node(socket, 0)?);
    state.add_compared_document(compared, "Rare Ruby")?;

    let preview = state.preview_compared_item(0, &ComparedItemPlace::Socket(socket))?;
    let power = state.compare_power_snapshot(0)?.compute(
        "TotalEHP",
        ComparePowerCategories {
            tree: false,
            items: true,
            skill_gems: false,
            support_gems: false,
            config: false,
        },
        &CancelToken::new(),
        &WorkProgress::new(),
    )?;
    assert!(
        preview.deltas.iter().all(|delta| delta.stat != "Tribute"),
        "{preview:?}"
    );
    assert_eq!(power.rows, []);
    Ok(())
}
