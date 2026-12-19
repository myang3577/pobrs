//! The rows, marks, and expanded lines of the Items view of the Compare tab.

use pob_build::ComparedItemPlace;
use pob_core::Game;

use super::{
    ItemSide, MISSING_NODE_TEXT, ModMark, SlotDiff, equipment_rows, item_details, jewel_rows,
    mod_mark, mod_marks,
};
use crate::BuildView;
use crate::tests::loaded_state;
use crate::views::tree::jewels::{JewelItemView, TreeJewelSocketView};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const LOOP: &str = "Rarity: RARE\nGale Loop\nSteel Ring\n+20 to Strength\n+5 to Dexterity";

fn build() -> Result<BuildView, Box<dyn std::error::Error>> {
    Ok(loaded_state()?.build_view()?.ok_or("no build view")?)
}

fn labels(primary: &BuildView, compared: &BuildView) -> Vec<String> {
    equipment_rows(primary, compared)
        .into_iter()
        .map(|row| row.label)
        .collect()
}

fn lines(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|line| (*line).to_owned()).collect()
}

#[test]
fn each_slot_shows_the_item_of_each_build_with_the_mark_between_them() -> TestResult {
    let primary = build()?;
    let mut compared = primary.clone();
    let ring = compared
        .items
        .iter_mut()
        .find(|item| item.slot == "Ring 1")
        .ok_or("no ring")?;
    ring.title = "Gale Loop — Steel Ring".to_owned();
    ring.raw = LOOP.to_owned();
    let rows = equipment_rows(&primary, &compared);
    let ring = rows
        .iter()
        .find(|row| row.label == "Ring 1")
        .ok_or("no row")?;
    assert_eq!(SlotDiff::of(ring).text(), "(different)");
    assert_eq!(ring.place, ComparedItemPlace::Slot("Ring 1".to_owned()));
    assert_eq!(
        ring.compared.as_ref().map(|side| side.rarity.as_str()),
        Some("rare")
    );
    let helmet = rows
        .iter()
        .find(|row| row.label == "Helmet")
        .ok_or("no row")?;
    assert_eq!(SlotDiff::of(helmet).text(), "(both empty)");
    let mut only_compared = ring.clone();
    only_compared.primary = None;
    assert_eq!(SlotDiff::of(&only_compared), SlotDiff::Missing);
    only_compared.primary = ring.compared.clone();
    assert_eq!(SlotDiff::of(&only_compared), SlotDiff::Match);
    assert_eq!(&labels(&primary, &primary)[..2], ["Weapon 1", "Weapon 2"]);
    Ok(())
}

#[test]
fn poe2_lists_the_third_weapon_set_when_either_build_has_it() -> TestResult {
    let mut base = build()?;
    base.game = Game::Poe2;
    base.sets.weapon_set_count = 2;
    assert!(!labels(&base, &base).contains(&"Weapon 1 Set 3".to_owned()));
    let mut with_set = base.clone();
    with_set.sets.weapon_set_count = 3;
    with_set
        .equipment_slots
        .extend(lines(&["Weapon 1 Set 3", "Weapon 2 Set 3"]));
    assert_eq!(
        labels(&base, &with_set)[..6],
        lines(&[
            "Weapon 1",
            "Weapon 2",
            "Weapon 1 Swap",
            "Weapon 2 Swap",
            "Weapon 1 Set 3",
            "Weapon 2 Set 3",
        ])
    );
    Ok(())
}

#[test]
fn poe2_shows_prosperos_coins_after_ring_3_when_either_build_has_them() -> TestResult {
    let mut primary = build()?;
    primary.game = Game::Poe2;
    let plain = labels(&primary, &primary);
    assert!(!plain.contains(&"Prospero's Coin 1".to_owned()));
    assert!(!plain.contains(&"Ring 3".to_owned()));
    let mut compared = primary.clone();
    compared
        .equipment_slots
        .extend(lines(&["Ring 3", "Prospero's Coin 1", "Prospero's Coin 2"]));
    let all = labels(&primary, &compared);
    let at = all
        .iter()
        .position(|label| label == "Ring 3")
        .ok_or("no Ring 3")?;
    assert_eq!(
        all[at..at + 4],
        lines(&["Ring 3", "Prospero's Coin 1", "Prospero's Coin 2", "Belt"])
    );
    let coin = equipment_rows(&primary, &compared)
        .into_iter()
        .find(|row| row.label == "Prospero's Coin 1")
        .ok_or("no coin row")?;
    assert!(coin.slot_missing, "the active build lacks the slot");
    Ok(())
}

#[test]
fn poe1_lists_the_abyssal_sockets_of_either_build_after_the_slots() -> TestResult {
    let primary = build()?;
    let mut compared = primary.clone();
    compared
        .equipment_slots
        .push("Belt Abyssal Socket 1".to_owned());
    let all = labels(&primary, &compared);
    assert_eq!(
        all.last().map(String::as_str),
        Some("Belt Abyssal Socket 1")
    );
    Ok(())
}

#[test]
fn a_jewel_in_an_unallocated_socket_shows_the_warning_of_upstream() -> TestResult {
    let jewel = JewelItemView {
        id: 3,
        title: "Brood Eye".to_owned(),
        raw: "Rarity: RARE\nBrood Eye\nCobalt Jewel".to_owned(),
    };
    let socket = TreeJewelSocketView {
        node_id: 9,
        node_name: "Jewel Socket".to_owned(),
        item_id: Some(3),
        item_title: Some("Brood Eye".to_owned()),
    };
    let mut primary = build()?;
    primary.jewel_items = vec![jewel.clone()];
    primary.jewel_sockets = Vec::new();
    primary.unallocated_jewel_sockets = vec![socket.clone()];
    let mut compared = build()?;
    compared.jewel_items = vec![jewel];
    compared.jewel_sockets = vec![socket];
    let rows = jewel_rows(&primary, &compared);
    let row = rows.first().ok_or("no jewel row")?;
    assert_eq!(row.label, "Socket #1");
    assert_eq!(row.place, ComparedItemPlace::Socket(9));
    assert_eq!(
        row.primary.as_ref().map(|side| side.unallocated),
        Some(true)
    );
    assert_eq!(
        row.compared.as_ref().map(|side| side.unallocated),
        Some(false)
    );
    assert_eq!(MISSING_NODE_TEXT, "  (tree missing allocated node)");
    Ok(())
}

#[test]
fn modifier_lines_are_marked_against_the_other_item() {
    let own = lines(&["+10 to Strength"]);
    let other = lines(&["+20 to Strength", "+5 to Dexterity"]);
    let marks = |mine: &[String], theirs: &[String]| -> Vec<&str> {
        let map = mod_marks(theirs);
        mine.iter()
            .map(|line| mod_mark(line, &map).prefix())
            .collect()
    };
    assert_eq!(marks(&own, &other), ["< "]);
    assert_eq!(marks(&other, &own), ["> ", "+ "]);
    assert_eq!(marks(&own, &own), [""]);
    let range = mod_marks(&lines(&["Adds 12 to 14 Fire Damage"]));
    assert_eq!(
        mod_mark("Adds 10 to 20 Fire Damage", &range),
        ModMark::Higher
    );
    let negative = mod_marks(&lines(&["-5% to Fire Resistance"]));
    assert_eq!(
        mod_mark("-10% to Fire Resistance", &negative),
        ModMark::Lower
    );
}

#[test]
fn item_details_read_the_card_or_else_the_modifier_lines_of_the_text() -> TestResult {
    let mut primary = build()?;
    let side = ItemSide {
        id: 99,
        title: "Gale Loop — Steel Ring".to_owned(),
        raw: format!("{LOOP}\nItem Level: 84\n--------\nCorrupted"),
        rarity: "rare".to_owned(),
        unallocated: false,
    };
    primary.item_cards.remove(&99);
    let details = item_details(&primary, &side);
    assert_eq!(
        details.mod_sections,
        [lines(&["+20 to Strength", "+5 to Dexterity"])]
    );
    assert_eq!(details.flags, ["Corrupted"]);
    assert_eq!(details.properties, Vec::<String>::new());
    let ring = primary
        .items
        .iter()
        .find(|item| item.slot == "Ring 1")
        .ok_or("no ring")?;
    let own = ItemSide {
        id: ring.id,
        title: ring.title.clone(),
        raw: ring.raw.clone(),
        rarity: "rare".to_owned(),
        unallocated: false,
    };
    assert!(primary.item_cards.contains_key(&ring.id));
    assert_eq!(
        item_details(&primary, &own).mod_sections,
        [lines(&["+10 to Strength"])]
    );
    Ok(())
}
