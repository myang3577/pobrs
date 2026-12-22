//! Unit tests for keyword alias disambiguation, canonical precedence, and generic-word drops.

use std::collections::BTreeMap;

use super::super::KeywordEntry;
use super::super::aliases::AliasCollector;

fn kw(name: &str, description: &str) -> KeywordEntry {
    KeywordEntry {
        name: name.to_owned(),
        description: description.to_owned(),
    }
}

#[test]
fn resolves_ambiguous_aliases_by_player_link_frequency() {
    let keywords = BTreeMap::from([
        ("Armour".to_owned(), kw("Armour Rating", "Reduces hits.")),
        ("ItemArmour".to_owned(), kw("Item Armour", "Local armour.")),
        ("Empowered".to_owned(), kw("Empowered Skills", "Empowered.")),
        (
            "MonsterMinionStrongerMinions1".to_owned(),
            kw("Empowered", "Monster buff."),
        ),
        ("Enraged".to_owned(), kw("Enraged", "Player rage buff.")),
        (
            "MonsterPeriodicEnrage2".to_owned(),
            kw("Enraged", "Monster rage buff."),
        ),
    ]);

    let mut collector = AliasCollector::default();
    collector.record_canonical_names(&keywords);

    // Neither keyword has canonical name "Armour", so 5 player links beat 2.
    for _ in 0..5 {
        collector.record_link("Armour", "Armour", true);
    }
    for _ in 0..2 {
        collector.record_link("ItemArmour", "Armour", true);
    }

    // Player-facing links beat both a monster canonical name and monster .csd links.
    collector.record_link("Empowered", "Empowered", true);
    collector.record_link("Empowered", "Empowered", true);
    for _ in 0..10 {
        collector.record_link("MonsterMinionStrongerMinions1", "Empowered", false);
    }

    let built = collector.build();
    assert_eq!(
        built.aliases.get("armour").map(String::as_str),
        Some("Armour")
    );
    assert_eq!(
        built.aliases.get("empowered").map(String::as_str),
        Some("Empowered")
    );
    // Zero-link canonical-name tie prefers the non-Monster keyword ID.
    assert_eq!(
        built.aliases.get("enraged").map(String::as_str),
        Some("Enraged")
    );
}

#[test]
fn exact_canonical_name_wins_before_link_counts() {
    let keywords = BTreeMap::from([
        ("Leech".to_owned(), kw("Leech", "General leech.")),
        ("LifeLeech".to_owned(), kw("Life Leech", "Recovers life.")),
        ("ManaLeech".to_owned(), kw("Mana Leech", "Recovers mana.")),
        (
            "PlayerPossessed".to_owned(),
            kw("Possessed", "Player possession."),
        ),
        (
            "SpiritPossessed".to_owned(),
            kw("Possessed", "Spirit possession."),
        ),
        (
            "EnragedSkills".to_owned(),
            kw("Enraged Skills", "Player rage skill."),
        ),
        (
            "MonsterPeriodicEnrage2".to_owned(),
            kw("Enraged", "Monster rage buff."),
        ),
    ]);

    let mut collector = AliasCollector::default();
    collector.record_canonical_names(&keywords);

    // Even with many player links on LifeLeech / ManaLeech, exact canonical Name "Leech" wins
    // when player-facing text links to it with that label.
    collector.record_link("Leech", "Leech", true);
    for _ in 0..10 {
        collector.record_link("LifeLeech", "Leech", true);
    }
    for _ in 0..5 {
        collector.record_link("ManaLeech", "Leech", true);
    }

    // When two player keywords share the same canonical Name, link counts still decide.
    collector.record_link("PlayerPossessed", "Possessed", true);
    for _ in 0..4 {
        collector.record_link("SpiritPossessed", "Possessed", true);
    }

    // Non-player keywords do not claim canonical-name precedence even when player-linked.
    collector.record_link("MonsterPeriodicEnrage2", "Enraged", true);
    for _ in 0..3 {
        collector.record_link("EnragedSkills", "Enraged", true);
    }

    let built = collector.build();
    assert_eq!(
        built.aliases.get("leech").map(String::as_str),
        Some("Leech")
    );
    assert_eq!(
        built.aliases.get("possessed").map(String::as_str),
        Some("SpiritPossessed")
    );
    assert_eq!(
        built.aliases.get("enraged").map(String::as_str),
        Some("EnragedSkills")
    );
}

#[test]
fn unlinked_single_word_canonical_name_loses_to_player_linked_definition() {
    let keywords = BTreeMap::from([
        ("Power".to_owned(), kw("Monster Power", "Monster strength.")),
        (
            "IncursionPower".to_owned(),
            kw("Power", "Generator room power."),
        ),
        ("Empowered".to_owned(), kw("Empowered Skills", "Empowered.")),
        (
            "ContainsMapBoss".to_owned(),
            kw("Empowerment", "Map boss empowerment."),
        ),
        (
            "Aggravate".to_owned(),
            kw("Aggravated Bleeding", "Aggravated bleed."),
        ),
        (
            "AggravateIgnite".to_owned(),
            kw("Aggravated Ignite", "Aggravated ignite."),
        ),
        ("Surge".to_owned(), kw("Elemental Surges", "Elemental.")),
        ("ChaosSurge".to_owned(), kw("Chaos Surge", "Chaos blast.")),
        ("Ward".to_owned(), kw("Ward", "Player ward.")),
        ("OtherWard".to_owned(), kw("Other Ward", "Monster ward.")),
    ]);

    let mut collector = AliasCollector::default();
    collector.record_canonical_names(&keywords);

    // Single-word canonical names with no player links lose to player-linked definitions.
    for _ in 0..5 {
        collector.record_link("Power", "Power", true);
    }
    for _ in 0..3 {
        collector.record_link("Empowered", "Empowerment", true);
    }

    // Multi-word canonical names still win over player-linked broader definitions.
    collector.record_link("Aggravate", "Aggravated Ignite", true);
    collector.record_link("Aggravate", "Aggravated Ignite", true);
    collector.record_link("Surge", "Chaos Surge", true);

    // When no candidate has player links, a single-word canonical name still beats monster links.
    for _ in 0..5 {
        collector.record_link("OtherWard", "Ward", false);
    }

    let built = collector.build();
    assert_eq!(
        built.aliases.get("power").map(String::as_str),
        Some("Power")
    );
    assert_eq!(
        built.aliases.get("empowerment").map(String::as_str),
        Some("Empowered")
    );
    assert_eq!(
        built.aliases.get("aggravated ignite").map(String::as_str),
        Some("AggravateIgnite")
    );
    assert_eq!(
        built.aliases.get("chaos surge").map(String::as_str),
        Some("ChaosSurge")
    );
    assert_eq!(built.aliases.get("ward").map(String::as_str), Some("Ward"));
}

#[test]
fn non_player_keywords_only_emit_player_linked_aliases() {
    let keywords = BTreeMap::from([
        (
            "AreaOfEffect".to_owned(),
            kw("Area of Effect", "Size of an area."),
        ),
        (
            "MonsterAreaOfEffect1".to_owned(),
            kw(
                "Increased Area of Effect",
                "Monster has 100% Increased Area of Effect.",
            ),
        ),
        (
            "ConquerorsEndurance".to_owned(),
            kw("Endurance", "50% more Life."),
        ),
        (
            "MonsterRarity".to_owned(),
            kw("Monster Rarity", "Monster rarity rules."),
        ),
        (
            "MonsterModifiers".to_owned(),
            kw("Monster Modifiers", "Modifiers on monsters."),
        ),
    ]);

    let mut collector = AliasCollector::default();
    collector.record_canonical_names(&keywords);
    // Monster-only links do not qualify a non-player keyword for an alias.
    collector.record_link("MonsterAreaOfEffect1", "Increased Area of Effect", false);
    collector.record_link("MonsterAreaOfEffect1", "Area of Effect", false);
    // Player-facing links allow player-referenced monster concepts to keep those linked aliases.
    collector.record_link("MonsterRarity", "Monster Rarity", true);
    collector.record_link("MonsterModifiers", "Monster Modifiers", true);
    collector.record_link("MonsterModifiers", "Modifiers", true);

    let built = collector.build();
    assert_eq!(
        built.aliases.get("area of effect").map(String::as_str),
        Some("AreaOfEffect")
    );
    assert!(!built.aliases.contains_key("increased area of effect"));
    assert!(!built.aliases.contains_key("endurance"));
    assert_eq!(
        built.aliases.get("monster rarity").map(String::as_str),
        Some("MonsterRarity")
    );
    assert_eq!(
        built.aliases.get("monster modifiers").map(String::as_str),
        Some("MonsterModifiers")
    );
    assert!(!built.aliases.contains_key("modifiers"));
}

#[test]
fn drops_generic_and_placeholder_aliases() {
    let keywords = BTreeMap::from([
        ("Hit".to_owned(), kw("Hit Damage", "Direct damage.")),
        ("SkillSpeed".to_owned(), kw("Skill Speed", "Speed.")),
        (
            "InflictWeakness".to_owned(),
            kw("Inflicting Weakness", "Applies a weakness."),
        ),
        (
            "DetonationTime".to_owned(),
            kw("Detonation Time", "Detonates after a delay."),
        ),
        (
            "Charges".to_owned(),
            kw("Charges", "Endurance, Frenzy, Power."),
        ),
        (
            "Consume".to_owned(),
            kw("Effect Consumption", "Consuming effects on enemies."),
        ),
        (
            "Conversion".to_owned(),
            kw("Damage Conversion", "Converts damage."),
        ),
        ("Affinity".to_owned(), kw("Affinity", "Trinity buff.")),
        ("Boosted".to_owned(), kw("Boosted", "Boosted skills.")),
        ("LifeLeech".to_owned(), kw("Life Leech", "Recovers life.")),
        ("ManaLeech".to_owned(), kw("Mana Leech", "Recovers mana.")),
    ]);

    let mut collector = AliasCollector::default();
    collector.record_canonical_names(&keywords);
    collector.record_link("Hit", "Damage", true);
    collector.record_link("SkillSpeed", "Skill", true);
    collector.record_link("InflictWeakness", "Inflicted", true);
    collector.record_link("InflictWeakness", "Inflicts", true);
    collector.record_link("DetonationTime", "detonate", true);
    collector.record_link("LifeLeech", "leeched", true);
    collector.record_link("ManaLeech", "leeches", true);
    collector.record_link("Consume", "Consume", true);
    collector.record_link("Conversion", "Convert", true);
    collector.record_link("Hit", "break {0}% of armour", true);
    collector.record_link("Hit", "Hits", true);

    let built = collector.build();
    assert_eq!(built.aliases.get("hits").map(String::as_str), Some("Hit"));
    assert_eq!(
        built.aliases.get("hit damage").map(String::as_str),
        Some("Hit")
    );
    assert_eq!(
        built.aliases.get("inflicting weakness").map(String::as_str),
        Some("InflictWeakness")
    );
    // Restored general-definition single words stay in aliases.
    assert_eq!(
        built.aliases.get("charges").map(String::as_str),
        Some("Charges")
    );
    assert_eq!(
        built.aliases.get("consume").map(String::as_str),
        Some("Consume")
    );
    assert_eq!(
        built.aliases.get("convert").map(String::as_str),
        Some("Conversion")
    );
    assert_eq!(
        built.aliases.get("affinity").map(String::as_str),
        Some("Affinity")
    );
    assert_eq!(
        built.aliases.get("boosted").map(String::as_str),
        Some("Boosted")
    );
    assert!(!built.aliases.contains_key("damage"));
    assert!(!built.aliases.contains_key("skill"));
    assert!(!built.aliases.contains_key("inflicted"));
    assert!(!built.aliases.contains_key("inflicts"));
    assert!(!built.aliases.contains_key("detonate"));
    assert!(!built.aliases.contains_key("leeched"));
    assert!(!built.aliases.contains_key("leeches"));
    assert!(!built.aliases.contains_key("break {0}% of armour"));
    assert_eq!(
        built.dropped_labels,
        vec![
            "break {0}% of armour".to_owned(),
            "damage".to_owned(),
            "detonate".to_owned(),
            "inflicted".to_owned(),
            "inflicts".to_owned(),
            "leeched".to_owned(),
            "leeches".to_owned(),
            "skill".to_owned(),
        ]
    );
}
