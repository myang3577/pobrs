use std::collections::BTreeMap;

use pob_core::Game;
use pob_core::breakdown::{BreakdownEntry, ModMetadata};
use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{KeywordFlags, ModFlags, ModTag, ModType, SourceTotal};

use super::breakdown_view::BreakdownCellTooltip;
use super::mod_table::{ModTableSpec, format_mod_name, format_mod_value, mod_section_table};
use crate::tests::game_data;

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
    let mut game_data = game_data(Game::Poe1)?;
    let tree_node = game_data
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
    let table = mod_section_table(&entries, &spec, &doc, &game_data).ok_or("missing table")?;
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
        &game_data,
    )
    .ok_or("missing untyped table")?;
    assert!(!untyped.columns[0].right);
    assert_eq!(untyped.columns[1].label, "Stat");
    assert_eq!(untyped.rows[0][0].spans[0].text, "+50 base");
    assert_eq!(untyped.rows[0][1].spans[0].text, "Life");
    Ok(())
}

fn notes_spec() -> ModTableSpec<'static> {
    ModTableSpec {
        label: None,
        explicit_mod_type: None,
        show_stat_column: false,
        source_totals: None,
    }
}

fn skill_type_entry(source: &str, value: f64, tags: Vec<ModTag>) -> BreakdownEntry {
    BreakdownEntry {
        mod_name: "Damage".to_owned(),
        mod_type: ModType::Inc,
        value,
        source: source.to_owned(),
        primary: true,
        meta: Some(ModMetadata {
            flags: ModFlags::NONE,
            keyword_flags: KeywordFlags::NONE,
            tags,
            raw_value: Some(value),
        }),
    }
}

fn notes_column_texts(
    game: Game,
    entries: &[BreakdownEntry],
) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let doc = BuildDocument::parse(
        "<PathOfBuilding><Build level=\"1\" className=\"Marauder\"/></PathOfBuilding>",
    )?;
    let game_data = game_data(game)?;
    let table =
        mod_section_table(entries, &notes_spec(), &doc, &game_data).ok_or("missing mod table")?;
    let notes_col = table
        .columns
        .iter()
        .position(|c| c.label == "Notes")
        .ok_or("missing Notes")?;
    Ok(table
        .rows
        .iter()
        .map(|row| row[notes_col].spans[0].text.clone())
        .collect())
}

#[test]
fn mod_table_formats_poe1_skill_type_tags_as_names() -> TestResult {
    let entries = vec![
        skill_type_entry(
            "Tree:1",
            10.0,
            vec![
                ModTag::SkillType {
                    skill_type: pob_poe1::calc::skill_type_id("Attack"),
                    neg: false,
                },
                ModTag::SkillType {
                    skill_type: pob_poe1::calc::skill_type_id("RangedAttack"),
                    neg: true,
                },
                ModTag::SkillType {
                    skill_type: 999_999,
                    neg: false,
                },
            ],
        ),
        skill_type_entry(
            "Tree:2",
            15.0,
            vec![ModTag::SkillTypeList {
                skill_types: vec![
                    pob_poe1::calc::skill_type_id("Fire"),
                    pob_poe1::calc::skill_type_id("Cold"),
                ],
                neg: false,
            }],
        ),
    ];
    assert_eq!(
        notes_column_texts(Game::Poe1, &entries)?,
        vec![
            "Skill type: Attack, Skill type: Not Ranged Attack, Skill type: ?",
            "Skill type: Fire / Cold",
        ]
    );
    Ok(())
}

#[test]
fn mod_table_formats_poe2_skill_type_tags_as_names() -> TestResult {
    let entries = vec![skill_type_entry(
        "Tree:1",
        20.0,
        vec![
            ModTag::SkillType {
                skill_type: pob_poe2::calc::skill_type_id("RangedAttack"),
                neg: false,
            },
            ModTag::SkillTypeList {
                skill_types: vec![
                    pob_poe2::calc::skill_type_id("Fire"),
                    pob_poe2::calc::skill_type_id("Cold"),
                ],
                neg: true,
            },
        ],
    )];
    assert_eq!(
        notes_column_texts(Game::Poe2, &entries)?,
        vec!["Skill type: Ranged Attack, Skill type: Not Fire / Cold"]
    );
    Ok(())
}

#[test]
fn normal_and_magic_items_do_not_include_metadata_lines_in_source_name_or_req_tooltips()
-> TestResult {
    use pob_core::breakdown::{BreakdownTable, CalcBreakdown};

    use super::breakdown_view::{BreakdownView, raw_item_name_and_rarity};

    let flask_text = "Rarity: MAGIC\n\
        Alchemist's Basalt Flask of the Dove\n\
        Unique ID: dec0cb2a5a5ffafd880fea516fab902d9c9cd44df5536d4e3ede72be52e03c1a\n\
        Item Level: 84\n\
        Quality: 20";
    assert_eq!(
        raw_item_name_and_rarity(flask_text),
        (
            "Alchemist's Basalt Flask of the Dove".to_owned(),
            Some("MAGIC".to_owned())
        )
    );
    let normal_text = "Rarity: NORMAL\nIron Ring\nItem Level: 12\n+10 to maximum Life";
    assert_eq!(
        raw_item_name_and_rarity(normal_text),
        ("Iron Ring".to_owned(), Some("NORMAL".to_owned()))
    );

    let doc = BuildDocument::parse(&format!(
        "<PathOfBuilding><Build level=\"90\" className=\"Marauder\"/>\
         <Items><Item id=\"11\">{flask_text}</Item></Items></PathOfBuilding>"
    ))?;
    let mut req = BreakdownTable::new(&["Source", "Name", "Str"]);
    req.rows.push(vec![
        "Item".to_owned(),
        "Alchemist's Basalt Flask of the Dove".to_owned(),
        "0".to_owned(),
    ]);
    let view = BreakdownView::from_breakdown(
        &CalcBreakdown {
            tables: vec![req],
            ..CalcBreakdown::default()
        },
        &doc,
    );
    assert_eq!(
        view.tables[0].rows[0][1].tooltip,
        Some(BreakdownCellTooltip::Item { item_id: 11 })
    );
    Ok(())
}

#[test]
fn source_name_resolves_poe1_tree_tooltip_from_real_calc_output() -> TestResult {
    use crate::evaluate::{CalcsSkillTarget, calcs_view};

    let mut poe1 = game_data(Game::Poe1)?;
    let poe1_life_node = poe1
        .tree
        .nodes
        .iter_mut()
        .find(|n| !n.name.is_empty() && n.class_start_index.is_none())
        .ok_or("missing poe1 node")?;
    poe1_life_node.group_id = Some(1);
    poe1_life_node.stats = vec!["10% increased maximum Life".to_owned()];
    let poe1_node_id = poe1_life_node.id;
    let poe1_node_name = poe1_life_node.name.clone();
    let poe1_doc = BuildDocument::parse(&format!(
        "<PathOfBuilding><Build level=\"10\" className=\"Marauder\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"{poe1_node_id}\"/></Tree>\
         </PathOfBuilding>"
    ))?;
    let poe1_view = calcs_view(
        &poe1_doc,
        &poe1,
        &CalcsSkillTarget::default(),
        Some("1.0.0.0"),
    )?;
    let poe1_table = poe1_view
        .cell_breakdown
        .as_ref()
        .and_then(|b| b.parts.iter().find_map(|p| p.mod_table.as_ref()))
        .ok_or("missing poe1 life mod table")?;
    let src_name_col = poe1_table
        .columns
        .iter()
        .position(|c| c.label == "Source Name")
        .ok_or("missing Source Name")?;
    assert!(
        poe1_table.rows.iter().any(|row| {
            row[src_name_col].spans.first().map(|s| s.text.as_str())
                == Some(poe1_node_name.as_str())
                && row[src_name_col].tooltip
                    == Some(BreakdownCellTooltip::PassiveNode {
                        node_id: poe1_node_id,
                    })
        }),
        "expected PassiveNode tooltip for PoE 1 Tree:<name> row"
    );
    Ok(())
}

#[test]
fn source_name_resolves_poe2_tree_and_item_tooltips_from_real_calc_output() -> TestResult {
    use crate::evaluate::{CalcsSkillTarget, calcs_view};

    let mut poe2 = game_data(Game::Poe2)?;
    let poe2_life_node = poe2
        .tree
        .nodes
        .iter_mut()
        .find(|n| !n.name.is_empty() && n.class_start_index.is_none())
        .ok_or("missing poe2 node")?;
    poe2_life_node.group_id = Some(2);
    poe2_life_node.stats = vec!["15% increased maximum Life".to_owned()];
    let poe2_node_id = poe2_life_node.id;
    let poe2_node_name = poe2_life_node.name.clone();
    if let Some(query) = poe2.display.calc_sections[1].sub_sections[0].rows[0].cells[0].entries[0]
        .mods
        .as_mut()
    {
        query.source = None;
    }
    let poe2_doc = BuildDocument::parse(&format!(
        "<PathOfBuilding2><Build level=\"10\" className=\"Warrior\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"{poe2_node_id}\"/></Tree>\
         <Items activeItemSet=\"1\">\
           <Item id=\"9\">Rarity: RARE\nDoom Bite\nIron Ring\nImplicits: 0\n10% increased maximum Life</Item>\
           <ItemSet id=\"1\"><Slot name=\"Ring 1\" itemId=\"9\"/></ItemSet>\
         </Items></PathOfBuilding2>"
    ))?;
    let poe2_view = calcs_view(
        &poe2_doc,
        &poe2,
        &CalcsSkillTarget::default(),
        Some("1.0.0.0"),
    )?;
    let poe2_table = poe2_view
        .cell_breakdown
        .as_ref()
        .and_then(|b| b.parts.iter().find_map(|p| p.mod_table.as_ref()))
        .ok_or("missing poe2 life mod table")?;
    let src_name_col = poe2_table
        .columns
        .iter()
        .position(|c| c.label == "Source Name")
        .ok_or("missing Source Name")?;
    assert!(
        poe2_table.rows.iter().any(|row| {
            row[src_name_col].spans.first().map(|s| s.text.as_str()) == Some("Doom Bite, Iron Ring")
                && row[src_name_col]
                    .spans
                    .first()
                    .and_then(|s| s.color.as_deref())
                    == Some("RARE")
                && row[src_name_col].tooltip == Some(BreakdownCellTooltip::Item { item_id: 9 })
        }),
        "expected Item tooltip and rarity color for PoE 2 Item:<title> row: {:?}",
        poe2_table.rows
    );
    assert!(
        poe2_table.rows.iter().any(|row| {
            row[src_name_col].spans.first().map(|s| s.text.as_str())
                == Some(poe2_node_name.as_str())
                && row[src_name_col].tooltip
                    == Some(BreakdownCellTooltip::PassiveNode {
                        node_id: poe2_node_id,
                    })
        }),
        "expected PassiveNode tooltip for PoE 2 Tree:<name> row: {:?}",
        poe2_table.rows
    );
    Ok(())
}
