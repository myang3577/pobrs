use crate::BuildState;

#[test]
fn saved_ranges_on_a_runed_item_keep_the_explicit_rolls_after_reload()
-> Result<(), Box<dyn std::error::Error>> {
    let xml = r#"<PathOfBuilding2><Build level="20" className="Sorceress"/><Items activeItemSet="1"><Item id="1">
Rarity: UNIQUE
Doedre's Tenure
Runemastered Stitched Gloves
Sockets: S
Implicits: 1
{rune}50% increased Glory generation
{range:0.1}(15-25)% reduced Cast Speed
100% increased Spell Damage
{range:0.1}+(10-15) to Intelligence
{range:0.1}+(20-30) to maximum Energy Shield
<ModRange id="2" range="0.4"/>
<ModRange id="4" range="0.2"/>
<ModRange id="5" range="0.6"/>
</Item><ItemSet id="1"/></Items></PathOfBuilding2>"#;
    let mut state = BuildState::new();
    state.import_build(xml)?;
    let saved = state.export_build_xml()?;
    for text in [xml, saved.as_str()] {
        state.import_build(text)?;
        let item = &state.active_build().ok_or("expected build")?.items[0];
        let controls = super::item_controls_meta(pob_core::Game::Poe2, item, None);
        let rolls: Vec<_> = controls
            .rollable_mods
            .iter()
            .map(|line| (line.line_id, line.range, line.uses_legacy_mod_range))
            .collect();
        assert_eq!(rolls, [(2, 0.4, true), (4, 0.2, true), (5, 0.6, true)]);
    }
    Ok(())
}

#[test]
fn rebuilt_bonded_lines_keep_explicit_roll_ids_aligned_when_a_rune_is_removed()
-> Result<(), Box<dyn std::error::Error>> {
    use serde_json::json;

    let game = pob_core::Game::Poe2;
    let mut game_data = crate::tests::game_data(game)?;
    game_data.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe2",
        "upstream_commit": "test",
        "bases": [{
            "name": "Runemastered Stitched Gloves", "item_type": "Gloves", "tags": ["armour"],
            "implicit_mod_types": [], "req_level": 1, "req_str": 0, "req_dex": 0,
            "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false,
            "armour": {"armour_min": 0, "armour_max": 0, "evasion_min": 0, "evasion_max": 0,
                "energy_shield_min": 30, "energy_shield_max": 30, "ward_min": 0, "ward_max": 0,
                "block_chance": 0, "movement_penalty": 0}
        }],
        "runes": [{
            "name": "Rune of Renown",
            "base_id": "",
            "slots": [{
                "slot": "gloves", "kind": "Rune", "req_level": 1,
                "can_socket_in_unique_items": true, "can_socket_in_jewellery": false,
                "can_socket_in_chakra_slots": false, "lines": ["50% increased Glory generation"],
                "stat_order": [2], "bonded": ["Banner Skills have 20% increased Aura Magnitudes"],
                "bonded_stat_order": [1]
            }]
        }]
    })))?;
    let xml = r#"<PathOfBuilding2><Build level="20" className="Sorceress"/><Items activeItemSet="1"><Item id="1">
Rarity: UNIQUE
Doedre's Tenure
Runemastered Stitched Gloves
Sockets: S
Implicits: 1
{rune}50% increased Glory generation
+(20-30) to maximum Energy Shield
<ModRange id="3" range="0.6"/>
</Item><ItemSet id="1"/></Items></PathOfBuilding2>"#;
    let mut state = BuildState::new();
    state.load_game_data(game_data);
    state.import_build(xml)?;
    let roll = |state: &BuildState| {
        let item = &state.active_build().ok_or("expected build")?.items[0];
        let game_data = state.game_data(game).ok_or("expected data")?;
        let controls = super::item_controls_meta(game, item, Some(game_data));
        let line = controls
            .rollable_mods
            .first()
            .ok_or("expected ranged modifier")?;
        Ok::<_, Box<dyn std::error::Error>>((line.line_id, line.range, line.uses_legacy_mod_range))
    };
    assert_eq!(roll(&state)?, (3, 0.6, true));
    state.set_item_rune(1, 0, None)?;
    assert_eq!(roll(&state)?, (1, 0.6, true));
    Ok(())
}
