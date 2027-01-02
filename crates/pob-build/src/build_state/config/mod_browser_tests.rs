//! Tests for custom modifier line validation, block previews, and the Mod Browser catalog.

use pob_core::Game;
use pob_core::mod_parser::strip_escapes;
use pob_data_gen::game_data::{AffixSource, AffixType, ItemAffixDef};
use pob_data_gen::tree::{NodeKind, TreeAlternateAscendancy, TreeNode};

use super::mod_browser::{ModBrowserEntry, build_mod_browser_entries, mod_template, sort_key};
use super::mod_lines::check_custom_mod_lines;
use super::tests::mod_block;
use crate::{BuildState, PreviewStatDelta};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const BUILD_XML: &str = r#"<PathOfBuilding>
<Build level="70" className="Marauder"/>
<Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes="1"/></Tree>
<Config activeConfigSet="1"><ConfigSet id="1">
  <CustomModifierBlock title="Core" enabled="true">+100 to maximum Life</CustomModifierBlock>
  <CustomModifierBlock title="Off" enabled="false">+50 to maximum Life</CustomModifierBlock>
</ConfigSet></Config>
</PathOfBuilding>"#;

fn tree_node(
    base: &TreeNode,
    id: u32,
    kind: NodeKind,
    ascendancy_name: Option<&str>,
    stats: &[&str],
    mastery_effect_ids: Vec<u32>,
) -> TreeNode {
    TreeNode {
        id,
        name: format!("Node {id}"),
        kind,
        ascendancy_name: ascendancy_name.map(str::to_owned),
        stats: stats.iter().map(|s| (*s).to_owned()).collect(),
        mastery_effect_ids,
        ..base.clone()
    }
}

fn affix(id: &str, source: AffixSource, lines: &[&str]) -> ItemAffixDef {
    ItemAffixDef {
        id: id.to_owned(),
        affix_type: AffixType::Prefix,
        source,
        affix_name: id.to_owned(),
        lines: lines.iter().map(|l| (*l).to_owned()).collect(),
        level: 1,
        group: id.to_owned(),
        families: Vec::new(),
        mod_tags: Vec::new(),
        stat_order: Vec::new(),
        weight_keys: Vec::new(),
        weight_vals: Vec::new(),
        weight_multiplier_keys: Vec::new(),
        weight_multiplier_vals: Vec::new(),
        allowed_types: Vec::new(),
    }
}

#[test]
fn strip_escapes_removes_digit_and_hex_codes() {
    assert_eq!(
        strip_escapes("  ^7+50 to maximum Life  "),
        "+50 to maximum Life"
    );
    assert_eq!(
        strip_escapes("^x8888FF10% increased Fire Damage^7"),
        "10% increased Fire Damage"
    );
    assert_eq!(strip_escapes("^zkeep"), "^zkeep");
}

#[test]
fn check_custom_mod_lines_identifies_supported_and_unsupported_lines() {
    let lines = vec![
        "+50 to maximum Life".to_owned(),
        "^x8888FF+20 to Strength".to_owned(),
        "not a real modifier at all".to_owned(),
        "# a comment".to_owned(),
        "   ".to_owned(),
    ];
    assert_eq!(
        check_custom_mod_lines(&crate::GameModParser::empty(Game::Poe1), &lines),
        vec![true, true, false, false, false]
    );
    assert_eq!(
        check_custom_mod_lines(&crate::GameModParser::empty(Game::Poe2), &lines),
        vec![true, true, false, false, false]
    );
}

#[test]
fn mod_template_and_sort_key_match_upstream_rules() {
    assert_eq!(
        mod_template("+(20-30) to maximum Life"),
        "+# to maximum life"
    );
    assert_eq!(
        mod_template("Adds (10-15) to (25-30) Fire Damage"),
        "adds # to # fire damage"
    );
    assert_eq!(
        sort_key(&mod_template("+50 to maximum Life")),
        "to maximum life"
    );
    assert_eq!(
        sort_key(&mod_template("10% increased Fire Damage")),
        "increased fire damage"
    );
}

#[test]
fn mod_browser_collects_tree_and_item_mods_dedupes_and_filters_unsupported() -> TestResult {
    let mut game_data = crate::tests::game_data(Game::Poe1)?;
    game_data
        .tree
        .alternate_ascendancies
        .push(TreeAlternateAscendancy {
            id: 1,
            upstream_id: "BloodlineA".to_owned(),
            name: "BloodlineA".to_owned(),
            start_node: None,
        });
    game_data
        .tree
        .mastery_effects
        .insert(9001, vec!["+50 to maximum Life".to_owned()]);
    let base_node = game_data.tree.nodes[0].clone();
    game_data.tree.nodes.extend([
        tree_node(
            &base_node,
            500,
            NodeKind::Notable,
            None,
            &["+30 to maximum Life", "completely unsupported text"],
            Vec::new(),
        ),
        tree_node(
            &base_node,
            501,
            NodeKind::Notable,
            Some("Juggernaut"),
            &["10% increased Attack Speed"],
            Vec::new(),
        ),
        tree_node(
            &base_node,
            502,
            NodeKind::Notable,
            Some("BloodlineA"),
            &["+15 to Strength"],
            Vec::new(),
        ),
        tree_node(&base_node, 503, NodeKind::Mastery, None, &[], vec![9001]),
    ]);
    game_data.data.item_affixes.extend([
        affix(
            "life_item",
            AffixSource::Explicit,
            &["+(40-60) to maximum Life"],
        ),
        affix("craft_str", AffixSource::Master, &["+(10-20) to Strength"]),
        affix(
            "veiled_dex",
            AffixSource::Veiled,
            &["+(20-30) to Dexterity"],
        ),
        affix(
            "cluster_skip",
            AffixSource::ClusterJewel,
            &["+77 to Intelligence"],
        ),
    ]);

    let entries =
        build_mod_browser_entries(&game_data.mod_parser, &game_data.tree, &game_data.data);
    let find = |needle: &str| entries.iter().find(|e| e.text.contains(needle));

    let life = find("to maximum Life").ok_or("missing life entry")?;
    assert_eq!(
        life,
        &ModBrowserEntry {
            text: "+30 to maximum Life".to_owned(),
            sources: vec![
                "Item mod".to_owned(),
                "Mastery Node".to_owned(),
                "Notable Node".to_owned(),
            ],
        }
    );
    let str_entry = find("to Strength").ok_or("missing strength entry")?;
    assert!(
        str_entry
            .sources
            .contains(&"Bloodline Notable Node".to_owned())
    );
    assert!(str_entry.sources.contains(&"Crafted mod".to_owned()));

    let dex = find("to Dexterity").ok_or("missing dex entry")?;
    assert_eq!(dex.text, "+25 to Dexterity");
    assert_eq!(dex.sources, vec!["Veiled mod".to_owned()]);

    let speed = find("Attack Speed").ok_or("missing speed entry")?;
    assert!(
        speed
            .sources
            .contains(&"Ascendancy Notable Node".to_owned())
    );

    assert!(find("completely unsupported").is_none());
    assert!(find("to Intelligence").is_none());
    Ok(())
}

/// The Mod Browser entries of the item affix lines of `pools`, without passive tree nodes.
fn item_pool_entries(
    game: Game,
    pools: &[(AffixSource, &str)],
) -> Result<Vec<ModBrowserEntry>, Box<dyn std::error::Error>> {
    let mut game_data = crate::tests::game_data(game)?;
    game_data.tree.nodes.clear();
    game_data.data.item_affixes = pools
        .iter()
        .enumerate()
        .map(|(index, (source, line))| affix(&format!("affix{index}"), *source, &[line]))
        .collect();
    Ok(build_mod_browser_entries(
        &game_data.mod_parser,
        &game_data.tree,
        &game_data.data,
    ))
}

#[test]
fn mod_browser_reads_the_item_mod_pools_of_upstream() -> TestResult {
    let item_mod = |text: &str| ModBrowserEntry {
        text: text.to_owned(),
        sources: vec!["Item mod".to_owned()],
    };
    let poe2 = item_pool_entries(
        Game::Poe2,
        &[
            (AffixSource::Explicit, "+77 to Intelligence"),
            (AffixSource::RuneInfluenced, "+78 to Intelligence"),
            (AffixSource::Essence, "+79 to Intelligence"),
            (AffixSource::Necropolis, "+80 to Intelligence"),
            (AffixSource::Jewel, "+(20-30) to Dexterity"),
            (AffixSource::Desecrated, "+(10-20) to Strength"),
        ],
    )?;
    assert_eq!(
        poe2,
        vec![item_mod("+25 to Dexterity"), item_mod("+15 to Strength"),]
    );

    let poe1 = item_pool_entries(
        Game::Poe1,
        &[
            (AffixSource::Essence, "+(20-30) to Dexterity"),
            (AffixSource::Necropolis, "+80 to Intelligence"),
        ],
    )?;
    assert_eq!(poe1, vec![item_mod("+25 to Dexterity")]);
    Ok(())
}

#[test]
fn preview_custom_mod_block_computes_toggle_delta_without_mutating_build() -> TestResult {
    let mut state = BuildState::new();
    state.load_game_data(crate::tests::game_data(Game::Poe1)?);
    state.import_build(BUILD_XML)?;

    let disable_core = state.preview_custom_mod_block(0, false)?;
    assert!(
        disable_core
            .iter()
            .any(|delta| delta.stat == "Life" && delta.delta < 0.0),
        "disabling +100 Life block should reduce Life, got {disable_core:?}"
    );

    let enable_off = state.preview_custom_mod_block(1, true)?;
    assert!(
        enable_off
            .iter()
            .any(|delta| delta.stat == "Life" && delta.delta > 0.0),
        "enabling +50 Life block should increase Life, got {enable_off:?}"
    );

    // Same-state or empty block returns no deltas.
    assert_eq!(
        state.preview_custom_mod_block(0, true)?,
        [] as [PreviewStatDelta; 0]
    );
    assert_eq!(
        state.preview_custom_mod_block(9, false)?,
        [] as [PreviewStatDelta; 0]
    );

    // Build must remain untouched.
    assert!(!state.can_undo());
    state.set_custom_modifier_blocks(vec![mod_block("Default", true, "")])?;
    assert_eq!(
        state.preview_custom_mod_block(0, false)?,
        [] as [PreviewStatDelta; 0]
    );
    Ok(())
}
