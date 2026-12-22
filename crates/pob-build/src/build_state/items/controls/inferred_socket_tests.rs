use super::tests::poe2_rune_data;
use crate::{BuildState, evaluate_build};

/// An item whose sockets come only from a `SocketCount` modifier.
const INFERRED_SOCKETS_XML: &str = "\
<PathOfBuilding2><Build level=\"20\" className=\"Sorceress\"/>\
<Items activeItemSet=\"1\"><Item id=\"1\">Rarity: RARE\n\
Ember Shroud\n\
Expert Hexer's Robe\n\
Item Level: 75\n\
Implicits: 0\n\
Has 2 Augment Sockets\n\
</Item><ItemSet id=\"1\"><Slot name=\"Body Armour\" itemId=\"1\"/></ItemSet></Items>\
</PathOfBuilding2>";

#[test]
fn a_rune_in_an_inferred_socket_writes_the_sockets_line() -> Result<(), Box<dyn std::error::Error>>
{
    let mut state = BuildState::new();
    state.load_game_data(poe2_rune_data()?);
    state.import_build(INFERRED_SOCKETS_XML)?;
    let fire = |state: &BuildState| -> Result<f64, Box<dyn std::error::Error>> {
        let doc = state.active_build().ok_or("missing build")?;
        let game_data = state.game_data(doc.game).ok_or("missing game data")?;
        Ok(evaluate_build(doc, game_data)?
            .stat("FireResist")
            .unwrap_or(0.0))
    };
    let before = fire(&state)?;

    state.set_item_rune(1, 0, Some("Desert Rune".to_owned()))?;
    let text = &state.active_build().ok_or("missing build")?.items[0].text;
    // Upstream writes a `Sockets:` line for the runes of inferred sockets (`Item.lua:2273-2282`).
    assert!(
        text.contains("Sockets: S S\nRune: Desert Rune\nRune: None"),
        "{text}"
    );
    assert!((fire(&state)? - (before + 12.0)).abs() < 1e-6);
    Ok(())
}
