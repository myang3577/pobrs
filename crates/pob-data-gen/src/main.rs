//! Command-line entry point for `pob-data-gen`.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use pob_core::Game;
use pob_data_gen::KeywordsExport;
use pob_data_gen::assets::export::summarize_manifest;
use pob_data_gen::assets::game_files::GameInstall;
use pob_data_gen::assets::{ExportAssetsConfig, GameAssetManifest, export_assets};
use pob_data_gen::constants::{GameConstants, SkillStatMapping};
use pob_data_gen::display::DisplayData;
use pob_data_gen::extract::cli::parse_game;
use pob_data_gen::extract::pins::{game_pin, parse_pins};
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::{AtlasTreeData, NodeKind, PassiveTreeData};
use serde_json::json;

fn write_json(mut summary: serde_json::Value, out: &mut impl Write) -> Result<(), String> {
    summary.sort_all_objects();
    let text = serde_json::to_string_pretty(&summary)
        .map_err(|err| format!("failed to serialize summary: {err}"))?;
    writeln!(out, "{text}").map_err(|err| format!("failed to write output: {err}"))
}

/// Counts the level rows that have interpolation types: skill levels and stat set levels.
fn count_stat_interpolation_rows(data: &GameDataBundle) -> (usize, usize) {
    let skill_rows = data.skills.iter().flat_map(|s| &s.levels);
    let stat_rows = data
        .skills
        .iter()
        .flat_map(|s| &s.stat_sets)
        .flat_map(|set| &set.levels);
    (
        skill_rows
            .filter(|row| !row.stat_interpolation.is_empty())
            .count(),
        stat_rows
            .filter(|row| !row.stat_interpolation.is_empty())
            .count(),
    )
}

fn inspect_game_data(path: &Path, out: &mut impl Write) -> Result<(), String> {
    let data = GameDataBundle::from_path(path)?;
    let (skill_interpolation_rows, stat_interpolation_rows) = count_stat_interpolation_rows(&data);
    let summary = json!({
        "game": data.game,
        "upstream_commit": data.upstream_commit,
        "base_count": data.bases.len(),
        "weapon_base_count": data.bases.iter().filter(|b| b.weapon.is_some()).count(),
        "armour_base_count": data.bases.iter().filter(|b| b.armor.is_some()).count(),
        "gem_count": data.gems.len(),
        "support_gem_count": data.gems.iter().filter(|g| g.is_support).count(),
        "skill_count": data.skills.len(),
        "support_skill_count": data.skills.iter().filter(|s| s.is_support).count(),
        "skill_level_stat_interpolation_rows": skill_interpolation_rows,
        "stat_level_stat_interpolation_rows": stat_interpolation_rows,
        "mana_multiplier_rows": data
            .skills
            .iter()
            .flat_map(|s| &s.levels)
            .filter(|row| row.mana_multiplier.is_some())
            .count(),
        "gems_with_additional_granted_effects": data
            .gems
            .iter()
            .filter(|g| !g.additional_granted_effect_ids.is_empty())
            .count(),
        "skills_with_stat_map": data
            .skills
            .iter()
            .filter(|s| s.stat_sets.iter().any(|set| !set.stat_map.is_empty()))
            .count(),
        "stat_sets_with_damage_incremental_effectiveness": data
            .skills
            .iter()
            .flat_map(|s| &s.stat_sets)
            .filter(|set| set.damage_incremental_effectiveness.is_some())
            .count(),
        "stat_sets_with_base_flags": data
            .skills
            .iter()
            .flat_map(|s| &s.stat_sets)
            .filter(|set| !set.base_flags.is_empty())
            .count(),
        "stat_map_entries": data
            .skills
            .iter()
            .flat_map(|s| &s.stat_sets)
            .map(|set| set.stat_map.len())
            .sum::<usize>(),
        "skills_with_base_mods": data
            .skills
            .iter()
            .filter(|s| {
                !s.base_mods.is_empty() || s.stat_sets.iter().any(|set| !set.base_mods.is_empty())
            })
            .count(),
        "skills_with_quality_stats": data
            .skills
            .iter()
            .filter(|s| !s.quality_stats.is_empty())
            .count(),
        "skills_with_alt_quality_stats": data
            .skills
            .iter()
            .filter(|s| !s.alt_quality_stats.is_empty())
            .count(),
        "bases_with_spirit": data.bases.iter().filter(|b| b.spirit.is_some()).count(),
        "bases_with_charm_limit": data.bases.iter().filter(|b| b.charm_limit.is_some()).count(),
        "bases_with_quality": data.bases.iter().filter(|b| b.quality.is_some()).count(),
        "rune_count": data.runes.len(),
        "unique_count": data.uniques.len(),
        "bases_with_implicit_mod_types": data
            .bases
            .iter()
            .filter(|b| !b.implicit_mod_types.is_empty())
            .count(),
    });
    write_json(summary, out)
}

/// The parts of a constants file that the summary counts.
#[derive(serde::Deserialize)]
struct ConstantsSummary {
    game: Game,
    upstream_commit: String,
    character_constants: BTreeMap<String, f64>,
    game_constants: BTreeMap<String, f64>,
    monster_constants: BTreeMap<String, f64>,
    monster_tables: BTreeMap<String, Vec<f64>>,
    skill_stat_map: BTreeMap<String, SkillStatMapping>,
}

/// Validates a constants file and writes its summary.
fn inspect_constants(path: &Path, out: &mut impl Write) -> Result<(), String> {
    let bytes =
        fs::read(path).map_err(|err| format!("failed to read {}: {err}", path.display()))?;
    let data: ConstantsSummary = serde_json::from_slice(&bytes)
        .map_err(|err| format!("invalid constants in {}: {err}", path.display()))?;
    GameConstants::from_path(data.game, path)?;
    let mods: usize = data.skill_stat_map.values().map(|m| m.mods.len()).sum();
    let group_mods: usize = data
        .skill_stat_map
        .values()
        .flat_map(|m| &m.groups)
        .map(|g| g.mods.len())
        .sum();
    let tables: BTreeMap<&String, usize> = data
        .monster_tables
        .iter()
        .map(|(name, values)| (name, values.len()))
        .collect();
    let summary = json!({
        "game": data.game,
        "upstream_commit": data.upstream_commit,
        "character_constant_count": data.character_constants.len(),
        "game_constant_count": data.game_constants.len(),
        "monster_constant_count": data.monster_constants.len(),
        "monster_table_count": data.monster_tables.len(),
        "monster_table_lengths": tables,
        "skill_stat_count": data.skill_stat_map.len(),
        "skill_stat_mod_count": mods + group_mods,
    });
    write_json(summary, out)
}

fn inspect_tree(path: &Path, out: &mut impl Write) -> Result<(), String> {
    let tree = PassiveTreeData::from_path(path)?;
    let summary = json!({
        "game": tree.game,
        "tree_version": tree.tree_version,
        "class_count": tree.classes.len(),
        "group_count": tree.groups.len(),
        "node_count": tree.nodes.len(),
        "keystone_count": tree.count_kind(NodeKind::Keystone),
        "notable_count": tree.count_kind(NodeKind::Notable),
        "jewel_socket_count": tree.count_kind(NodeKind::JewelSocket),
        "mastery_node_count": tree.count_kind(NodeKind::Mastery),
        "mastery_effect_count": tree.mastery_effects.len(),
    });
    write_json(summary, out)
}

fn inspect_atlas_tree(path: &Path, out: &mut impl Write) -> Result<(), String> {
    let atlas = AtlasTreeData::from_path(path)?;
    let summary = json!({
        "game": atlas.tree.game,
        "tree_version": atlas.tree.tree_version,
        "variant": atlas.variant,
        "start_node": atlas.start_node,
        "points": atlas.points,
        "group_count": atlas.tree.groups.len(),
        "node_count": atlas.tree.nodes.len(),
        "keystone_count": atlas.tree.count_kind(NodeKind::Keystone),
        "notable_count": atlas.tree.count_kind(NodeKind::Notable),
        "mastery_node_count": atlas.tree.count_kind(NodeKind::Mastery),
        "choice_node_count": atlas.choice_nodes().count(),
        "gateway_pair_count": atlas.gateways.len(),
        "connection_override_count": atlas.connections.len(),
    });
    write_json(summary, out)
}

fn inspect_display(path: &Path, out: &mut impl Write) -> Result<(), String> {
    let data = DisplayData::from_path(path)?;
    let summary = json!({
        "game": data.game,
        "upstream_commit": data.upstream_commit,
        "sidebar_lines": data.sidebar.len(),
        "minion_sidebar_lines": data.minion_sidebar.len(),
        "calc_sections": data.calc_sections.len(),
    });
    write_json(summary, out)
}

fn inspect_assets(path: &Path, out: &mut impl Write) -> Result<(), String> {
    let manifest = GameAssetManifest::from_path(path)?;
    let summary = serde_json::to_value(summarize_manifest(&manifest))
        .map_err(|err| format!("failed to encode summary: {err}"))?;
    write_json(summary, out)
}

fn inspect_keywords(path: &Path, out: &mut impl Write) -> Result<(), String> {
    let data = KeywordsExport::from_path(path)?;
    let summary = json!({
        "game": data.game,
        "client_build": data.client_build,
        "keyword_count": data.keywords.len(),
        "line_count": data.lines.len(),
    });
    write_json(summary, out)
}

struct ParsedTreeArt {
    tree_art: BTreeMap<String, PathBuf>,
    atlas_tree_art: BTreeMap<String, PathBuf>,
}

/// Parses `<version>=<dir>` and `atlas:<version>=<dir>` arguments: the GGG passive tree and
/// `PoE 1` Atlas tree exports of each version.
fn parse_tree_art(args: &[String]) -> Result<ParsedTreeArt, String> {
    let mut tree_art = BTreeMap::new();
    let mut atlas_tree_art = BTreeMap::new();
    for arg in args {
        let (target, key, dir) = if let Some(rest) = arg.strip_prefix("atlas:") {
            let (version, dir) = rest
                .split_once('=')
                .filter(|(version, dir)| !version.is_empty() && !dir.is_empty())
                .ok_or_else(|| {
                    format!("invalid atlas tree art '{arg}': expected atlas:<version>=<dir>")
                })?;
            (&mut atlas_tree_art, version, dir)
        } else {
            let (version, dir) = arg
                .split_once('=')
                .filter(|(version, dir)| !version.is_empty() && !dir.is_empty())
                .ok_or_else(|| format!("invalid tree art '{arg}': expected <version>=<dir>"))?;
            (&mut tree_art, version, dir)
        };
        if target.insert(key.to_owned(), PathBuf::from(dir)).is_some() {
            return Err(format!("tree version {key} has more than one tree art"));
        }
    }
    Ok(ParsedTreeArt {
        tree_art,
        atlas_tree_art,
    })
}

/// Runs `export-assets`. For `PoE 2`, the first trailing argument is `<skill-icons.json>` written
/// by `prepare-extracted-skills`; the remaining trailing arguments are `<version>=<dir>` or
/// `atlas:<version>=<dir>` tree art.
fn run_export_assets(
    [game_arg, pins_path, data_src, frozen_dir, out_dir, install]: [&str; 6],
    rest: &[String],
    out: &mut impl Write,
) -> Result<(), String> {
    let game = parse_game(game_arg)?;
    let (skill_icons, tree_art_args) = match game {
        Game::Poe1 => (None, rest),
        Game::Poe2 => {
            let (first, tail) = rest
                .split_first()
                .ok_or_else(|| "export-assets poe2 requires <skill-icons.json>".to_owned())?;
            (Some(PathBuf::from(first)), tail)
        }
    };
    let pins_text = fs::read_to_string(pins_path)
        .map_err(|err| format!("failed to read {pins_path}: {err}"))?;
    let pins = parse_pins(&pins_text)?;
    let pin = game_pin(&pins, game)?;
    let client_build = pin
        .client_build
        .ok_or_else(|| format!("{pins_path}: [{game}] has no client_build"))?;
    if pin.trees.is_empty() {
        return Err(format!("{pins_path}: [{game}] has no trees"));
    }
    let ParsedTreeArt {
        tree_art,
        atlas_tree_art,
    } = parse_tree_art(tree_art_args)?;
    let summary = export_assets(&ExportAssetsConfig {
        game,
        upstream_commit: pin.commit.clone(),
        target_tree: pin.target_tree.clone(),
        tree_versions: pin.trees.clone(),
        atlas_tree_versions: pin.atlas_tree_versions()?,
        data_src: PathBuf::from(data_src),
        frozen_dir: PathBuf::from(frozen_dir),
        install: GameInstall::vendored(PathBuf::from(install), client_build),
        skill_icons,
        tree_art,
        atlas_tree_art,
        out_dir: PathBuf::from(out_dir),
    })?;
    let val =
        serde_json::to_value(summary).map_err(|err| format!("failed to encode summary: {err}"))?;
    write_json(val, out)
}

fn run_export_item_art(
    [game, install, client_build, out_dir]: [&str; 4],
    out: &mut impl Write,
) -> Result<(), String> {
    use pob_data_gen::item_art::{ItemArtConfig, export_item_art};
    let summary = export_item_art(&ItemArtConfig {
        game: parse_game(game)?,
        install: GameInstall::parse([install, client_build])?,
        out_dir: PathBuf::from(out_dir),
    })?;
    let val =
        serde_json::to_value(summary).map_err(|err| format!("failed to encode summary: {err}"))?;
    write_json(val, out)
}

const USAGE: &str = "usage: pob-data-gen compare-json <expected.json> <actual.json> | \
    check-sources <poe1|poe2> <pins.toml> <data-src> <upstream-repo> | \
    export-tree poe1 <version> <pins.toml> <data-src> <input.json> <out.json> | \
    export-tree poe2 <version> <pins.toml> <poe2-install> <out.json> | \
    export-atlas-tree poe1 <version> <standard|ruthless> <pins.toml> <input.json> <out.json> | \
    export-atlas-tree poe2 <version> <pins.toml> <Content.ggpk or Steam folder> <out.json> | \
    inspect-tree <tree.json> | \
    inspect-atlas-tree <atlas.json> | inspect-game-data \
    <game-data.json> | inspect-constants <constants.json> | inspect-display \
    <display.json> | inspect-assets <manifest.json> | inspect-keywords <keywords.json> | \
    convert-schema <spec.lua> <out.json> [<overrides.json>] | merge-bases <game-data.json> \
    <bases.json> | merge-extracted-bases \
    <poe1|poe2> <pins.toml> <install> <game-data.json> | merge-extracted-runes \
    poe2 <pins.toml> <install> <game-data.json> | merge-minions <poe1|poe2> \
    <pins.toml> <install> <data-src> <game-data.json> | merge-boss-skills \
    <poe1|poe2> <pins.toml> <install> <data-src> <game-data.json> | \
    merge-extracted-tables <poe1|poe2> \
    <pins.toml> <install> <game-data.json> | build-uniques <poe1|poe2> <data-src> \
    <pins.toml> <install> <tree.json> <mods.json> <extracted-dir> <game-data.json> | \
    export-assets <poe1|poe2> <pins.toml> <data-src> <frozen-assets-dir> <out-assets-dir> \
    <Content.ggpk or Steam folder> [<skill-icons.json> (poe2)] \
    [<tree-version>=<ggg-tree-export>...] | export-item-art <poe1|poe2> \
    <Content.ggpk or Steam folder> <client-build> <out-items-dir> | export-bases \
    <poe1|poe2> <install> <client-build> <out-bases.json> | data-parity \
    <poe1|poe2> <install> <client-build> <upstream-bases.json> <ledger-dir> \
    <repo-root> | export-mods <poe1|poe2> <install> <client-build> \
    <out-mods.json> | prepare-extracted-mods <poe1|poe2> <pins.toml> <install> \
    <out-mods.json> | data-parity-mods <poe1|poe2> <extracted.json> \
    <upstream.json> <ledger-dir> <repo-root> | data-parity-costs <poe1|poe2> \
    <install> <client-build> <upstream-costs.json> <ledger-dir> <repo-root> | \
    data-parity-flavour-text <poe1|poe2> <install> <client-build> \
    <upstream-flavour-text.json> <ledger-dir> <repo-root> | \
    prepare-extracted-essence <poe1|poe2> <pins.toml> <install> <out.json> | \
    data-parity-essence <poe1|poe2> <install> <client-build> \
    <upstream-essence.json> <ledger-dir> <repo-root> | \
    prepare-extracted-liquid-emotions <poe1|poe2> <pins.toml> <install> <out.json> | \
    data-parity-liquid-emotions <poe1|poe2> <install> <client-build> \
    <upstream-liquid-emotions.json> <ledger-dir> <repo-root> | \
    data-parity-stat-descriptions <poe1|poe2> <install> <client-build> \
    <upstream.json> <ledger-dir> <repo-root> | data-parity-minions <poe1|poe2> \
    <install> <client-build> <data-src> <upstream.json> <ledger-dir> <repo-root> | \
    export-skills <poe1|poe2> <install> <client-build> <data-src> <out.json> | \
    prepare-extracted-skills <poe1|poe2> <pins.toml> <install> <data-src> <out-dir> | \
    init-game-data <poe1|poe2> <pins.toml> <skill-json-dir> <out.json> | \
    data-parity-boss-skills poe1 <install> <client-build> <data-src> <upstream.json> \
    <ledger-dir> <repo-root> | \
    data-parity-<enchantments|cluster-jewels|crucible|tattoos|legion> <poe1|poe2> \
    <install> <client-build> <upstream.json> <ledger-dir> <repo-root> | export-legion \
    <poe1|poe2> <Content.ggpk or Steam folder> <client-build> <out-legion.json> | export-timeless \
    <Content.ggpk or Steam folder> <client-build> <data.json> <legion.json> <game-data.json> \
    <out-timeless-dir> <out-index.json> | check-timeless <Content.ggpk or Steam folder> \
    <client-build> <data.json> <legion.json> <committed-timeless-dir> \
    <committed-game-data.json> <scratch-dir> | export-display <poe1|poe2> \
    <pins.toml> <data-src> <out.json> | export-constants <poe1|poe2> <pins.toml> \
    <Content.ggpk or Steam folder> <data-src> <out.json> | export-keywords \
    <poe1|poe2> <pins.toml> <Content.ggpk or Steam folder> <out.json> | export-reference \
    <poe1|poe2> <pins.toml> <Content.ggpk or Steam folder> <out.json> | merge-rule-tables \
    <poe1|poe2> <data-src> <mods.json> <extracted-dir> <game-data.json> | merge-jewel-radii \
    <poe1|poe2> <pins.toml> <install> <data-src> <game-data.json> | \
    merge-timeless-jewel-types <poe1|poe2> <pins.toml> <install> <game-data.json> | \
    merge-item-affixes <poe1|poe2> <data-src> <mods.json> <extracted-dir> \
    <game-data.json> | merge-melee-skills <extracted-dir> <game-data.json> | update-spawn-weights \
    <craft-of-exile.json> <patch> <game-data-poe2.json> <data-src-dir>";

fn run_cli(args: &[String], out: &mut impl Write) -> Result<(), String> {
    if let Some(result) = pob_data_gen::extract::cli::dispatch_extract_cli(args) {
        let (summary, failure) = result?;
        write_json(summary, out)?;
        return failure.map_or(Ok(()), Err);
    }
    if let Some(summary) = pob_data_gen::game_data::dispatch_timeless_cli(args) {
        return write_json(summary?, out);
    }
    if let Some(summary) = pob_data_gen::game_data::dispatch_uniques_cli(args) {
        return write_json(summary?, out);
    }
    if let Some(summary) = pob_data_gen::game_data::dispatch_item_tables_cli(args) {
        return write_json(summary?, out);
    }
    if let Some(summary) = pob_data_gen::rule_tables::dispatch_rule_tables_cli(args) {
        return write_json(summary?, out);
    }
    if let Some(result) = pob_data_gen::tree::export::dispatch_tree_export_cli(args) {
        return result;
    }
    match args {
        [cmd, expected, actual] if cmd == "compare-json" => {
            pob_data_gen::extract::data_parity::compare_json(Path::new(expected), Path::new(actual))
        }
        [cmd, path] if cmd == "inspect-tree" => inspect_tree(Path::new(path), out),
        [cmd, path] if cmd == "inspect-atlas-tree" => inspect_atlas_tree(Path::new(path), out),
        [cmd, path] if cmd == "inspect-game-data" => inspect_game_data(Path::new(path), out),
        [cmd, path] if cmd == "inspect-constants" => inspect_constants(Path::new(path), out),
        [cmd, path] if cmd == "inspect-display" => inspect_display(Path::new(path), out),
        [cmd, path] if cmd == "inspect-assets" => inspect_assets(Path::new(path), out),
        [cmd, path] if cmd == "inspect-keywords" => inspect_keywords(Path::new(path), out),
        [
            cmd,
            game,
            pins_path,
            data_src,
            frozen_dir,
            out_dir,
            install,
            rest @ ..,
        ] if cmd == "export-assets" => run_export_assets(
            [game, pins_path, data_src, frozen_dir, out_dir, install],
            rest,
            out,
        ),
        [cmd, game, install, client_build, out_dir] if cmd == "export-item-art" => {
            run_export_item_art([game, install, client_build, out_dir], out)
        }
        _ => Err(USAGE.to_owned()),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let Err(err) = run_cli(&args, &mut io::stdout().lock()) else {
        return ExitCode::SUCCESS;
    };
    let _ = writeln!(io::stderr().lock(), "pob-data-gen error: {err}");
    ExitCode::FAILURE
}

#[cfg(test)]
mod tests {
    use pob_data_gen::game_data::{UniqueItemDef, check_unique_texts};

    use super::*;

    #[test]
    fn unique_text_must_start_with_its_title_and_base() {
        let unique = |raw: &str| UniqueItemDef {
            name: "That Which Was Taken".to_owned(),
            base_name: "Crimson Jewel".to_owned(),
            item_type: "Jewel".to_owned(),
            raw: raw.to_owned(),
            league: None,
            source: None,
            req_level: 0,
            req_str: 0,
            req_dex: 0,
            req_int: 0,
        };
        let good = unique("Rarity: UNIQUE\nThat Which Was Taken\nCrimson Jewel\nLimited to: 1");
        let wrong_title =
            unique("Rarity: UNIQUE\nItem Class: Jewels\nCrimson Jewel\nThat Which Was Taken");
        let wrong_base = unique("Rarity: UNIQUE\nThat Which Was Taken\nLimited to: 1");
        assert_eq!(check_unique_texts(std::slice::from_ref(&good)), Ok(()));
        assert!(
            check_unique_texts(&[good.clone(), wrong_title])
                .is_err_and(|error| error.contains("Item Class: Jewels"))
        );
        assert!(check_unique_texts(&[good, wrong_base]).is_err());
    }

    #[test]
    fn write_json_sorts_object_keys_recursively() -> Result<(), Box<dyn std::error::Error>> {
        let mut out = Vec::new();
        write_json(
            json!({
                "game": "poe1",
                "upstream_commit": "abc",
                "character_constant_count": 3,
                "nested": { "zeta": 1, "alpha": 2 },
            }),
            &mut out,
        )?;
        let text = String::from_utf8(out)?;
        assert_eq!(
            text,
            "{\n  \"character_constant_count\": 3,\n  \"game\": \"poe1\",\n  \"nested\": {\n    \"alpha\": 2,\n    \"zeta\": 1\n  },\n  \"upstream_commit\": \"abc\"\n}\n"
        );
        Ok(())
    }
}
