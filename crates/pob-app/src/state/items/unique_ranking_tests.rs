use pob_core::Game;
use pob_data_gen::game_data::UniqueItemDef;

use crate::edit_tests::{doc, state_with};
use crate::tests::bundle;
use crate::{ItemRankStat, MAX_UNIQUE_RANK_CANDIDATES, evaluate_build};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn unique(name: &str, item_type: &str, base_name: &str, life: u32) -> UniqueItemDef {
    UniqueItemDef {
        name: name.to_owned(),
        base_name: base_name.to_owned(),
        item_type: item_type.to_owned(),
        raw: format!("Rarity: UNIQUE\n{name}\n{base_name}\nImplicits: 0\n+{life} to maximum Life"),
    }
}

#[test]
fn ranking_ring_two_matches_direct_equip_for_both_games() -> TestResult {
    for (game, root, class) in [
        (Game::Poe1, "PathOfBuilding", "Marauder"),
        (Game::Poe2, "PathOfBuilding2", "Sorceress"),
    ] {
        let xml = format!(
            r#"<{root}><Build level="50" className="{class}"/>
            <Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree>
            <Items activeItemSet="1">
            <Item id="3">Rarity: RARE
Old Band
Gold Ring
+20 to maximum Life</Item>
            <ItemSet id="1"><Slot name="Ring 2" itemId="3"/></ItemSet></Items></{root}>"#
        );
        let mut state = state_with(&xml)?;
        let mut bundle = bundle(game)?;
        bundle.data.uniques = vec![
            unique("Low Band", "Ring", "Gold Ring", 12),
            unique("Wrong Band", "Belt", "Leather Belt", 150),
            unique("High Band", "Ring", "Gold Ring", 80),
            unique("Other Ring", "Ring", "Gold Ring", 100),
        ];
        state.load_bundle(bundle);
        let snapshot = state.unique_ranking_snapshot("Ring 2", Some("Ring"), Some("bAnD"))?;
        let original = doc(&state)?.clone();
        let ranking = snapshot.compute(ItemRankStat::Life)?;
        assert_eq!(
            ranking,
            state.rank_uniques_for_slot(
                "Ring 2",
                Some("Ring"),
                Some("band"),
                ItemRankStat::Life
            )?
        );
        assert_eq!(doc(&state)?, &original);
        assert!(!state.can_undo());
        let names: Vec<_> = ranking
            .entries
            .iter()
            .map(|entry| entry.name.as_str())
            .collect();
        assert_eq!(names, ["High Band", "Low Band"]);
        assert_eq!(ranking.total_candidates, 2);
        assert!(!ranking.truncated);

        for entry in &ranking.entries {
            state.equip_custom_item("Ring 2", &entry.raw)?;
            let output = evaluate_build(doc(&state)?, state.bundle(game).ok_or("missing bundle")?)?;
            let life = output.stat("Life").ok_or("missing Life")?;
            let expected = life - ranking.baseline_value;
            assert!((entry.delta - expected).abs() <= 1e-6);
            assert!((entry.relative_delta - expected / ranking.baseline_value).abs() <= 1e-6);
            state.undo()?;
        }
    }
    Ok(())
}

#[test]
fn ranking_caps_candidates_by_name_before_evaluating_tied_deltas() -> TestResult {
    let mut state = state_with(
        "<PathOfBuilding><Build className=\"Marauder\"/>\
         <Tree><Spec classId=\"1\" nodes=\"1\"/></Tree></PathOfBuilding>",
    )?;
    let mut bundle = bundle(Game::Poe1)?;
    bundle.data.uniques = (0..130)
        .rev()
        .map(|id| unique(&format!("Belt {id:03}"), "Belt", "Leather Belt", 20))
        .collect();
    bundle
        .data
        .uniques
        .push(unique("A Ring", "Ring", "Gold Ring", 99));
    state.load_bundle(bundle);
    let result = state.rank_uniques_for_slot("Belt", None, None, ItemRankStat::Life)?;
    assert_eq!(result.entries.len(), MAX_UNIQUE_RANK_CANDIDATES);
    assert_eq!(result.total_candidates, 130);
    assert!(result.truncated);
    assert_eq!(
        result.entries.first().ok_or("missing entries")?.name,
        "Belt 000"
    );
    assert_eq!(
        result.entries.last().ok_or("missing entries")?.name,
        "Belt 127"
    );
    Ok(())
}

#[test]
fn poe2_limb_slot_accepts_transcendent_limb_uniques() -> TestResult {
    let mut state = state_with(
        "<PathOfBuilding2><Build level=\"40\" className=\"Sorceress\"/>\
         <Tree><Spec classId=\"1\" nodes=\"1\"/></Tree></PathOfBuilding2>",
    )?;
    let mut bundle = bundle(Game::Poe2)?;
    bundle.data.uniques = vec![
        unique("Vaal Arm", "Transcendent Limb", "Guarding Arm", 60),
        unique("Vaal Leg", "Transcendent Limb", "Striding Leg", 80),
        unique("Wrong Ring", "Ring", "Gold Ring", 100),
    ];
    state.load_bundle(bundle);
    let result = state.rank_uniques_for_slot("Arm 1", None, None, ItemRankStat::Life)?;
    let names: Vec<_> = result.entries.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["Vaal Arm"]);
    Ok(())
}
