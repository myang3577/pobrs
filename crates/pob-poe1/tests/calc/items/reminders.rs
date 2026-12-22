//! The reminder texts of the modifier lines of item cards, from the stat descriptions of the
//! client.

use pob_core::Game;
use pob_core::build_xml::RawItem;
use pob_core::item::card::ItemCard;
use pob_core::item::card_note::CardNote;
use pob_poe1::calc::item_card;
use pob_poe1::item::ItemBases;

use crate::calc::fixtures::START_NODE;
use crate::{TestResult, constants, data, tree};

const VEST: &str = "Rarity: RARE\nDoom Shell\nPlate Vest\n\
    25% chance to Impale Enemies on Hit with Attacks\nMelee Hits Fortify\n\
    You have Onslaught if you've changed Stance Recently";

fn card(ruthless: bool) -> Result<ItemCard, Box<dyn std::error::Error>> {
    let raw = RawItem {
        id: 1,
        text: VEST.to_owned(),
        ..RawItem::default()
    };
    let bundle = data()?;
    Ok(item_card(
        &raw,
        &bundle,
        &ItemBases::from_bundle(&bundle),
        (&tree(&[START_NODE])?, &constants()?),
        crate::parser(),
        ruthless,
    ))
}

/// The reminder texts of each line of `card`.
fn reminders(card: &ItemCard) -> Vec<(&str, Vec<String>)> {
    card.lines
        .iter()
        .map(|line| {
            let texts = match &line.note {
                Some(CardNote::Reminders(texts)) => texts.clone(),
                _ => Vec::new(),
            };
            (line.text.as_str(), texts)
        })
        .collect()
}

#[test]
fn item_lines_get_the_reminder_texts_of_their_stat_descriptions() -> TestResult {
    let texts = &pob_fixtures::shipped_bundle(Game::Poe1)?
        .stat_descriptions
        .reminder_texts;
    let text = |id: &str, ruthless: bool| texts.get(id).map(|text| text.shown(ruthless).to_owned());
    let impale = text("ReminderTextImpale", false).ok_or("no Impale reminder")?;
    let onslaught = text("ReminderTextOnslaught", false).ok_or("no Onslaught reminder")?;
    let ruthless = text("ReminderTextOnslaught", true).ok_or("no Onslaught reminder")?;
    assert_ne!(onslaught, ruthless);
    assert_eq!(
        reminders(&card(false)?),
        [
            (
                "25% chance to Impale Enemies on Hit with Attacks",
                vec![impale]
            ),
            // Fortify on melee hit has two reminders and Fortify on hit none.
            ("Melee Hits Fortify", Vec::new()),
            (
                "You have Onslaught if you've changed Stance Recently",
                vec![onslaught]
            ),
        ]
    );
    assert_eq!(
        reminders(&card(true)?)[2].1,
        [ruthless],
        "a Ruthless build shows the Ruthless text"
    );
    Ok(())
}
