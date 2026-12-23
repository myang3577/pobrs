//! Unit tests for the collection of linked client lines.

use std::collections::BTreeSet;

use super::super::lines::LineCollector;

fn collect(texts: &[&str]) -> Vec<String> {
    let ids = BTreeSet::from(["Critical".to_owned(), "Hit".to_owned(), "Ignite".to_owned()]);
    let mut collector = LineCollector::new(&ids);
    for text in texts {
        collector.record(text);
    }
    collector.build()
}

#[test]
fn keeps_only_the_lines_with_links_to_exported_keywords() {
    assert_eq!(
        collect(&[
            "{0:+d}% chance to [Ignite] for {1} seconds\nother line",
            "Area contains a Breach",
            "Drops a [ChaosOrb|Chaos Orb]",
            "[Hit|{0}]",
        ]),
        ["#% chance to [Ignite] for # seconds"]
    );
}

#[test]
fn the_most_frequent_links_of_a_line_win() {
    let hit = "{0}% more [Critical|Critical Hit] chance";
    let chance = "{0}% more [Critical|Critical Hit chance]";
    assert_eq!(
        collect(&[chance, hit, hit]),
        ["#% more [Critical|Critical Hit] chance"]
    );
    assert_eq!(
        collect(&[hit, chance]),
        ["#% more [Critical|Critical Hit chance]"],
        "a tie takes the first in the alphabet"
    );
}
