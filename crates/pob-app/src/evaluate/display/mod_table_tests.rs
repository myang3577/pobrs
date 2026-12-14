use std::collections::BTreeMap;

use pob_core::Game;
use pob_core::breakdown::{BreakdownEntry, ModMetadata};
use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{KeywordFlags, ModFlags, ModTag, ModType, SourceTotal};

use super::breakdown_view::BreakdownCellTooltip;
use super::mod_table::{ModTableSpec, format_mod_name, format_mod_value, mod_section_table};
use crate::tests::bundle;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn formats_mod_names_and_values_like_upstream() {
    assert_eq!(format_mod_name("ElementalResist"), "Elemental Resist");
    assert_eq!(format_mod_name("Weapon1Damage"), "Weapon 1 Damage");
    assert_eq!(
        format_mod_name("Multiplier:FrenzyCharge"),
        "Multiplier: Frenzy Charge"
    );

    assert_eq!(format_mod_value(12.0, ModType::Base), "+12 base");
    assert_eq!(format_mod_value(-5.5, ModType::Base), "-5.5 base");
    assert_eq!(format_mod_value(20.0, ModType::Inc), "20% increased");
    assert_eq!(format_mod_value(-15.0, ModType::Inc), "15% reduced");
    assert_eq!(format_mod_value(30.0, ModType::More), "30% more");
    assert_eq!(format_mod_value(-10.0, ModType::More), "10% less");
    assert_eq!(format_mod_value(75.0, ModType::Override), "Override: 75");
    assert_eq!(format_mod_value(1.0, ModType::Flag), "True");
}

fn sample_entries(tree_node_id: u32) -> Vec<BreakdownEntry> {
    vec![
        BreakdownEntry {
            mod_name: "Life".to_owned(),
            mod_type: ModType::Base,
            value: 50.0,
            source: "Item:7:Steel Ring".to_owned(),
            primary: true,
            meta: Some(ModMetadata {
                flags: ModFlags::ATTACK,
                keyword_flags: KeywordFlags::NONE,
                tags: vec![ModTag::Condition {
                    var: "LowLife".to_owned(),
                    neg: false,
                }],
                raw_value: Some(50.0),
            }),
        },
        BreakdownEntry {
            mod_name: "Life".to_owned(),
            mod_type: ModType::Base,
            value: 20.0,
            source: format!("Tree:{tree_node_id}"),
            primary: true,
            meta: None,
        },
    ]
}

#[test]
fn mod_section_table_formats_columns_right_alignment_and_tooltips() -> TestResult {
    let mut game_bundle = bundle(Game::Poe1)?;
    let tree_node = game_bundle
        .tree
        .nodes
        .iter_mut()
        .find(|node| !node.name.is_empty())
        .ok_or("missing named tree node")?;
    tree_node.group_id = Some(1);
    let tree_node_id = tree_node.id;
    let tree_node_name = tree_node.name.clone();
    let doc = BuildDocument::parse(
        "<PathOfBuilding><Build level=\"90\" className=\"Marauder\"/>\
         <Items><Item id=\"7\">Rarity: RARE\nDoom Bite\nSteel Ring\n+50 to maximum Life</Item></Items>\
         </PathOfBuilding>",
    )?;
    let entries = sample_entries(tree_node_id);
    let totals = BTreeMap::from([(
        "Item".to_owned(),
        vec![SourceTotal {
            mod_type: ModType::Base,
            mod_name: None,
            total: 50.0,
        }],
    )]);
    let spec = ModTableSpec {
        label: Some("All modifiers"),
        explicit_mod_type: Some(ModType::Base),
        show_stat_column: false,
        source_totals: Some(&totals),
    };
    let table = mod_section_table(&entries, &spec, &doc, &game_bundle).ok_or("missing table")?;
    let headers: Vec<&str> = table.columns.iter().map(|c| c.label.as_str()).collect();
    assert_eq!(
        headers,
        vec!["Value", "Skill types", "Notes", "Source", "Source Name"]
    );
    assert!(table.columns[0].right);

    let item_row = &table.rows[0];
    assert_eq!(item_row[0].spans[0].text, "50");
    assert_eq!(item_row[1].spans[0].text, "Attack");
    assert_eq!(item_row[2].spans[0].text, "Condition: Low Life");
    assert!(matches!(
        item_row[3].tooltip,
        Some(BreakdownCellTooltip::Lines { .. })
    ));
    assert_eq!(item_row[4].spans[0].text, "Doom Bite, Steel Ring");
    assert_eq!(item_row[4].spans[0].color.as_deref(), Some("RARE"));
    assert_eq!(
        item_row[4].tooltip,
        Some(BreakdownCellTooltip::Item { item_id: 7 })
    );

    let tree_row = &table.rows[1];
    assert_eq!(tree_row[4].spans[0].text, tree_node_name);
    assert_eq!(
        tree_row[4].tooltip,
        Some(BreakdownCellTooltip::PassiveNode {
            node_id: tree_node_id
        })
    );

    let untyped = mod_section_table(
        &entries,
        &ModTableSpec {
            label: None,
            explicit_mod_type: None,
            show_stat_column: true,
            source_totals: None,
        },
        &doc,
        &game_bundle,
    )
    .ok_or("missing untyped table")?;
    assert!(!untyped.columns[0].right);
    assert_eq!(untyped.columns[1].label, "Stat");
    assert_eq!(untyped.rows[0][0].spans[0].text, "+50 base");
    assert_eq!(untyped.rows[0][1].spans[0].text, "Life");
    Ok(())
}
