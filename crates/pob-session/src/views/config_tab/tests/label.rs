//! The short names of the options.

use crate::views::config_tab::label::{blank_text, short_label};

#[test]
fn a_short_name_leaves_out_the_question_and_the_count() {
    for (label, name) in [
        ("Do you use Power Charges?", "Power Charges"),
        ("# of Power Charges (if not maximum):", "Power Charges"),
        ("Do your Minions use Power Charges?", "Minion Power Charges"),
        ("Do your minions have Onslaught?", "Minion Onslaught"),
        ("Do you have Onslaught?", "Onslaught"),
        ("Have Massive Shrine?", "Massive Shrine"),
        ("Are you always on Full Life?", "Always on Full Life"),
        ("Are you Leeching Life?", "Leeching Life"),
        ("Have you Hit Recently?", "Hit Recently"),
        ("Have you been Hit Recently?", "Been Hit Recently"),
        ("Has a Minion Died Recently?", "Minion Died Recently"),
        ("Is the enemy Chilled?", "Chilled"),
        ("Is the enemy a Boss?", "Enemy type"),
        ("Is Cat's Stealth active?", "Cat's Stealth"),
        ("Is Slipstream active?:", "Slipstream"),
        ("Do you have a Flask active?", "Flask active"),
        ("Ailment calculation mode:", "Ailment calculation"),
        (
            "#% of Curse Expired on enemy:",
            "% of Curse Expired on enemy",
        ),
        (
            "# of Non-Shocked Enemies Shocked  Recently:",
            "Non-Shocked Enemies Shocked Recently",
        ),
        (
            "# Chaos Golem = # Stone Golem:",
            "# Chaos Golem = # Stone Golem",
        ),
        ("Prefix", "Prefix"),
        ("", ""),
    ] {
        assert_eq!(short_label(label), name, "{label}");
    }
}

#[test]
fn a_blank_count_uses_what_the_label_says() {
    let charges = "# of Power Charges (if not maximum):";
    assert_eq!(blank_text(charges, Some("5")).as_deref(), Some("Max 5"));
    assert_eq!(blank_text(charges, None).as_deref(), Some("Max"));
    let elusive = "Effect of Elusive (if not average):";
    assert_eq!(blank_text(elusive, None).as_deref(), Some("Average"));
    assert_eq!(blank_text("# of Rage:", Some("30")), None);
}
