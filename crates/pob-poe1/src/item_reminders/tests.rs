use std::collections::BTreeMap;

use pob_core::item::card::{CardLine, CardLineKind, CardSection};
use pob_core::item::card_note::CardNote;
use pob_data_gen::stat_descriptions::{
    ReminderText, StatDescription, StatDescriptionScope, StatDescriptionVariant, StatDescriptions,
};

use super::{ITEM_SCOPE, ItemReminders, normalized};

fn variant(text: &str, ids: &[&str]) -> StatDescriptionVariant {
    StatDescriptionVariant {
        limits: Vec::new(),
        text: text.to_owned(),
        transforms: Vec::new(),
        gem_quality: false,
        reminder_ids: ids.iter().map(|id| (*id).to_owned()).collect(),
    }
}

fn reminder(text: &str, ruthless_text: Option<&str>) -> ReminderText {
    ReminderText {
        text: text.to_owned(),
        ruthless_text: ruthless_text.map(str::to_owned),
    }
}

/// The item scope with one description for each variant of `variants`, and a gem scope with a
/// variant that items do not use.
fn descriptions(variants: Vec<StatDescriptionVariant>) -> StatDescriptions {
    let scope = |variants: Vec<StatDescriptionVariant>| StatDescriptionScope {
        parent: None,
        descriptions: variants
            .into_iter()
            .map(|variant| StatDescription {
                stats: vec!["stat".to_owned()],
                variants: vec![variant],
            })
            .collect(),
        stat_index: BTreeMap::new(),
    };
    StatDescriptions {
        scopes: BTreeMap::from([
            (ITEM_SCOPE.to_owned(), scope(variants)),
            (
                "gem_stat_descriptions".to_owned(),
                scope(vec![variant("Supported Skills Gem", &["ReminderTextGem"])]),
            ),
        ]),
        value_names: BTreeMap::new(),
        reminder_texts: BTreeMap::from([
            ("ReminderTextImpale".to_owned(), reminder("(Impale)", None)),
            (
                "ReminderTextFortify".to_owned(),
                reminder("(Fortify)", None),
            ),
            ("ReminderTextGem".to_owned(), reminder("(Gem)", None)),
            (
                "ReminderTextOnslaught".to_owned(),
                reminder("(Onslaught, standard)", Some("(Onslaught, Ruthless)")),
            ),
            ("ReminderTextDnt".to_owned(), reminder("[DNT] Hidden", None)),
            (
                "ReminderTextTwoLines".to_owned(),
                reminder("(First line\nSecond line)", None),
            ),
        ]),
    }
}

fn line(text: &str) -> CardLine {
    CardLine {
        section: CardSection::Explicit,
        kind: CardLineKind::Explicit,
        text: text.to_owned(),
        range_text: text.to_owned(),
        supported: true,
        disabled: false,
        source: None,
        note: None,
    }
}

/// The reminder texts of each line of a card with the lines `texts`.
fn notes(reminders: &ItemReminders, texts: &[&str], ruthless: bool) -> Vec<Vec<String>> {
    let mut lines: Vec<CardLine> = texts.iter().map(|text| line(text)).collect();
    reminders.set_notes(&mut lines, ruthless);
    lines
        .into_iter()
        .map(|line| match line.note {
            Some(CardNote::Reminders(texts)) => texts,
            Some(_) | None => Vec::new(),
        })
        .collect()
}

/// The reminder texts of a line without reminders.
const NONE: Vec<String> = Vec::new();

fn texts(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|text| (*text).to_owned()).collect()
}

#[test]
fn numbers_signs_decimals_ranges_and_placeholders_become_hashes() {
    for (line, template) in [
        ("+12 to maximum Life", "{0:+d} to maximum Life"),
        ("-5% to Fire Resistance", "{0}% to Fire Resistance"),
        (
            "+1.5% to Critical Strike Chance",
            "+{0}% to Critical Strike Chance",
        ),
        (
            "(10-20)% increased Attack Speed",
            "{}% increased Attack Speed",
        ),
        (
            "Adds (1-2) to (30-40) Physical Damage",
            "Adds {0} to {1:d} Physical Damage",
        ),
        ("(-10--5)% to Cold Resistance", "{0:+}% to Cold Resistance"),
    ] {
        assert_eq!(
            normalized(line, false),
            normalized(template, true),
            "{line} matches {template}"
        );
    }
    assert_eq!(
        normalized("  Adds 1-2 to 3.5 Physical Damage ", false),
        "Adds # to # Physical Damage"
    );
    assert_eq!(
        normalized("Non-Channelling (Melee)", false),
        "Non-Channelling (Melee)"
    );
    assert_eq!(
        normalized("{0} Stacks", false),
        "{#} Stacks",
        "only a template has placeholders"
    );
}

#[test]
fn a_line_of_one_template_gets_its_reminders() {
    let reminders = ItemReminders::new(&descriptions(vec![
        variant(
            "{0}% chance to Impale Enemies on Hit",
            &["ReminderTextImpale"],
        ),
        variant("{0}% increased Attack Speed", &[]),
    ]));
    assert_eq!(
        notes(
            &reminders,
            &[
                "25% chance to Impale Enemies on Hit",
                "10% increased Attack Speed"
            ],
            false
        ),
        [texts(&["(Impale)"]), NONE]
    );
    assert_eq!(
        notes(&reminders, &["Supported Skills Gem"], false),
        [NONE],
        "items use only the item scope"
    );
}

#[test]
fn a_template_of_variants_with_other_reminders_gets_none() {
    // `Melee Hits Fortify`: one source has two IDs, another has none.
    let reminders = ItemReminders::new(&descriptions(vec![
        variant(
            "Melee Hits Fortify",
            &["ReminderTextFortify", "ReminderTextImpale"],
        ),
        variant("Melee Hits Fortify", &[]),
        variant(
            "{0}% chance to Impale Enemies on Hit",
            &["ReminderTextImpale"],
        ),
        variant(
            "{0:+d}% chance to Impale Enemies on Hit",
            &["ReminderTextImpale"],
        ),
    ]));
    assert_eq!(
        notes(
            &reminders,
            &["Melee Hits Fortify", "+20% chance to Impale Enemies on Hit"],
            false
        ),
        [NONE, texts(&["(Impale)"])],
        "templates that differ only in their placeholders keep the same reminders"
    );
}

#[test]
fn the_reminders_of_a_variant_of_two_lines_show_below_its_last_line() {
    let reminders = ItemReminders::new(&descriptions(vec![variant(
        "Gain Onslaught for {0} seconds\nwhen you Kill",
        &["ReminderTextOnslaught"],
    )]));
    assert_eq!(
        notes(
            &reminders,
            &["Gain Onslaught for 4 seconds", "when you Kill"],
            false
        ),
        [NONE, texts(&["(Onslaught, standard)"])]
    );
}

#[test]
fn ruthless_texts_dnt_texts_and_line_breaks() {
    let reminders = ItemReminders::new(&descriptions(vec![
        variant(
            "You have Onslaught",
            &["ReminderTextDnt", "ReminderTextOnslaught"],
        ),
        variant("Hidden Lantern", &["ReminderTextDnt"]),
        variant("Two lines", &["ReminderTextTwoLines"]),
    ]));
    let lines = ["You have Onslaught", "Hidden Lantern", "Two lines"];
    assert_eq!(
        notes(&reminders, &lines, false),
        [
            texts(&["(Onslaught, standard)"]),
            NONE,
            texts(&["(First line\nSecond line)"])
        ]
    );
    assert_eq!(
        notes(&reminders, &lines[..1], true),
        [texts(&["(Onslaught, Ruthless)"])]
    );
}

#[test]
fn a_card_shows_each_reminder_once() {
    let reminders = ItemReminders::new(&descriptions(vec![
        variant(
            "{0}% chance to Impale Enemies on Hit",
            &["ReminderTextImpale"],
        ),
        variant(
            "Impale Fortify",
            &["ReminderTextImpale", "ReminderTextFortify"],
        ),
    ]));
    assert_eq!(
        notes(
            &reminders,
            &[
                "25% chance to Impale Enemies on Hit",
                "25% chance to Impale Enemies on Hit",
                "Impale Fortify",
            ],
            false
        ),
        [texts(&["(Impale)"]), NONE, texts(&["(Fortify)"])]
    );
}
