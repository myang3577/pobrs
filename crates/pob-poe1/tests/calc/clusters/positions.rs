//! Notable positions of cluster jewels (upstream `itemLib.getClusterJewelNotablePositions`).

use pob_poe1::calc::{NotablePlace, cluster_notable_positions};
use pob_poe1::item::ParsedItem;

fn positions(text: &str) -> Vec<(String, NotablePlace)> {
    cluster_notable_positions(&ParsedItem::parse(text, crate::parser()), crate::parser())
        .into_iter()
        .map(|notable| (notable.name, notable.place))
        .collect()
}

#[test]
fn large_cluster_notables_sit_around_its_sockets() {
    let found = positions(
        "Rarity: RARE\nDoom Spiral\nLarge Cluster Jewel\nAdds 8 Passive Skills\n\
         2 Added Passive Skills are Jewel Sockets\n1 Added Passive Skill is Wizardry\n\
         1 Added Passive Skill is Adrenaline\n1 Added Passive Skill is Aerialist",
    );
    assert_eq!(
        found,
        [
            ("Adrenaline".to_owned(), NotablePlace::Front),
            ("Aerialist".to_owned(), NotablePlace::Back),
            ("Wizardry".to_owned(), NotablePlace::Front),
        ]
    );
}

#[test]
fn medium_cluster_with_four_nodes_moves_its_notables() {
    let found = positions(
        "Rarity: UNIQUE\nMegalomaniac\nMedium Cluster Jewel\nAdds 4 Passive Skills\n\
         1 Added Passive Skill is Adrenaline\n1 Added Passive Skill is Aerialist\n\
         1 Added Passive Skill is Wizardry",
    );
    let places: Vec<_> = found.into_iter().map(|(_, place)| place).collect();
    assert_eq!(
        places,
        [NotablePlace::Front, NotablePlace::Back, NotablePlace::Front]
    );
}

#[test]
fn small_cluster_notable_is_at_the_end_and_unknown_notables_have_no_place() {
    let small = "Rarity: RARE\nSpark\nSmall Cluster Jewel\nAdds 3 Passive Skills\n\
                 1 Added Passive Skill is Wizardry";
    assert_eq!(
        positions(small),
        [("Wizardry".to_owned(), NotablePlace::End)]
    );
    let unknown = small.replace("Wizardry", "Not A Notable");
    assert_eq!(positions(&unknown), [] as [(String, NotablePlace); 0]);
}
