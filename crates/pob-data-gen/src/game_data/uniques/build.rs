//! Orchestrates building `uniques`, `rares`, `viscera`, and `foulborn` from `data-src/<game>/`
//! and writing them into a game data bundle JSON file.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use pob_core::Game;
use pob_core::mod_scalability::ModScalability;
use serde::Deserialize;
use serde_json::{Value, json};

use super::foulborn::build_foulborn;
use super::generated_poe1::{build_poe1_generated, load_poe1_install_data};
use super::generated_poe2::build_poe2_generated;
use super::mods::ModsFile;
use super::rares::build_rares;
use super::text::{BaseIndex, read_item_blocks};
use super::unique_parse::parse_unique;
use super::viscera::build_viscera;
use super::{FoulbornModDef, RareTemplateDef, UniqueItemDef};
use crate::assets::export::replace_file_atomic;
use crate::assets::game_files::GameInstall;
use crate::extract::cli::parse_game;
use crate::extract::pins::{game_pin, parse_pins};
use crate::game_data::{BaseItemDef, GemDef, SkillDef};
use crate::tree::PassiveTreeData;

/// Static unique item file categories for `PoE` 1 (matching upstream `Data.lua` `itemTypes` +
/// `race` + `new`).
const POE1_UNIQUE_CATEGORIES: &[&str] = &[
    "amulet", "axe", "belt", "body", "boots", "bow", "claw", "dagger", "fishing", "flask",
    "gloves", "graft", "helmet", "jewel", "mace", "new", "quiver", "race", "ring", "shield",
    "staff", "sword", "tincture", "wand",
];

/// Static unique item file categories for `PoE` 2 (matching upstream `Data.lua` `itemTypes` +
/// `race` + `new`).
const POE2_UNIQUE_CATEGORIES: &[&str] = &[
    "amulet",
    "axe",
    "belt",
    "body",
    "boots",
    "bow",
    "claw",
    "coin",
    "crossbow",
    "dagger",
    "fishing",
    "flail",
    "flask",
    "focus",
    "gloves",
    "helmet",
    "incursionlimb",
    "jewel",
    "mace",
    "new",
    "quiver",
    "race",
    "ring",
    "sceptre",
    "shield",
    "spear",
    "staff",
    "sword",
    "talisman",
    "traptool",
    "wand",
];

/// Partial bundle fields read before writing `uniques`, `rares`, `viscera`, and `foulborn`.
#[derive(Deserialize)]
struct BundleInputs {
    bases: Vec<BaseItemDef>,
    #[serde(default)]
    renamed_bases: BTreeMap<String, String>,
    gems: Vec<GemDef>,
    skills: Vec<SkillDef>,
    mod_scalability: ModScalability,
}

/// Checks that the text of each unique has its name as the title and its base below it.
///
/// # Errors
///
/// Returns an error naming the first unique whose header lines do not match.
pub fn check_unique_texts(uniques: &[UniqueItemDef]) -> Result<(), String> {
    for unique in uniques {
        let mut header = unique.raw.lines().skip(1);
        let (title, base) = (header.next(), header.next());
        if title != Some(unique.name.as_str()) || base != Some(unique.base_name.as_str()) {
            return Err(format!(
                "the text of unique '{}' ({}) starts with title {title:?} and base {base:?}",
                unique.name, unique.base_name
            ));
        }
    }
    Ok(())
}

struct BuildUniquesArgs<'a> {
    game: Game,
    data_src_dir: &'a Path,
    pins_path: &'a Path,
    install_path: &'a Path,
    tree_path: &'a Path,
    mods_path: &'a Path,
    extracted_dir: &'a Path,
    bundle_path: &'a Path,
}

/// Dispatches `build-uniques` CLI commands. Returns `None` for any other subcommand.
#[must_use]
pub fn dispatch_uniques_cli(args: &[String]) -> Option<Result<Value, String>> {
    match args {
        [
            cmd,
            game,
            data_src_dir,
            pins_path,
            install_path,
            tree_path,
            mods_path,
            extracted_dir,
            bundle_path,
        ] if cmd == "build-uniques" => Some(parse_game(game).and_then(|game| {
            run_build_uniques(&BuildUniquesArgs {
                game,
                data_src_dir: Path::new(data_src_dir),
                pins_path: Path::new(pins_path),
                install_path: Path::new(install_path),
                tree_path: Path::new(tree_path),
                mods_path: Path::new(mods_path),
                extracted_dir: Path::new(extracted_dir),
                bundle_path: Path::new(bundle_path),
            })
        })),
        _ => None,
    }
}

fn run_build_uniques(args: &BuildUniquesArgs<'_>) -> Result<Value, String> {
    let BuildUniquesArgs {
        game,
        data_src_dir,
        pins_path,
        install_path,
        tree_path,
        mods_path,
        extracted_dir,
        bundle_path,
    } = *args;
    let bundle_bytes = fs::read(bundle_path)
        .map_err(|err| format!("failed to read {}: {err}", bundle_path.display()))?;
    let inputs: BundleInputs = serde_json::from_slice(&bundle_bytes)
        .map_err(|err| format!("invalid bundle JSON in {}: {err}", bundle_path.display()))?;
    let mods = ModsFile::from_path(mods_path)?;
    let tree = PassiveTreeData::from_path(tree_path)?;
    let bases = BaseIndex::new(&inputs.bases, &inputs.renamed_bases);

    let game_src_dir = data_src_dir.join(match game {
        Game::Poe1 => "poe1",
        Game::Poe2 => "poe2",
    });
    let uniques_dir = game_src_dir.join("uniques");
    let special_dir = uniques_dir.join("special");

    let generated = match game {
        Game::Poe1 => {
            let pins_text = fs::read_to_string(pins_path)
                .map_err(|err| format!("failed to read {}: {err}", pins_path.display()))?;
            let pins = parse_pins(&pins_text)?;
            let pin = game_pin(&pins, Game::Poe1)?;
            let client_build = pin
                .client_build
                .ok_or_else(|| "PoE 1 pin is missing client_build".to_owned())?;
            let install = GameInstall::vendored(PathBuf::from(install_path), client_build);
            let install_data = load_poe1_install_data(&install)?;
            build_poe1_generated(
                &special_dir,
                &inputs.gems,
                &inputs.skills,
                &mods,
                &tree,
                &install_data,
            )?
        }
        Game::Poe2 => {
            build_poe2_generated(&special_dir, &inputs.gems, &inputs.skills, &mods, &tree)?
        }
    };
    if generated.is_empty() {
        return Err(format!("generated no uniques for {game}"));
    }

    let uniques = collect_uniques(game, &uniques_dir, generated, &bases)?;
    if uniques.is_empty() {
        return Err(format!("no uniques built for {game}"));
    }
    check_unique_texts(&uniques)?;

    let rares = build_rares(
        game,
        &game_src_dir.join("rares.txt"),
        &bases,
        &mods,
        &inputs.mod_scalability,
    )?;

    let viscera: Vec<RareTemplateDef> = if game == Game::Poe1 {
        let viscera_path = extracted_dir.join("viscera.json");
        build_viscera(&viscera_path, &bases)?
    } else {
        Vec::new()
    };

    let foulborn: Vec<FoulbornModDef> = if game == Game::Poe1 {
        build_foulborn(&game_src_dir.join("foulborn.toml"), &mods)?
    } else {
        Vec::new()
    };

    write_tables(
        bundle_path,
        &bundle_bytes,
        &uniques,
        &rares,
        &viscera,
        &foulborn,
    )?;

    Ok(json!({
        "game": game,
        "unique_count": uniques.len(),
        "rare_count": rares.len(),
        "viscera_count": viscera.len(),
        "foulborn_count": foulborn.len(),
    }))
}

fn collect_uniques(
    game: Game,
    uniques_dir: &Path,
    generated: Vec<String>,
    bases: &BaseIndex<'_>,
) -> Result<Vec<UniqueItemDef>, String> {
    let static_cats = match game {
        Game::Poe1 => POE1_UNIQUE_CATEGORIES,
        Game::Poe2 => POE2_UNIQUE_CATEGORIES,
    };
    let mut by_category: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for &cat in static_cats {
        let path = uniques_dir.join(format!("{cat}.txt"));
        by_category.insert(cat, read_item_blocks(&path)?);
    }
    by_category.insert("generated", generated);

    let mut uniques = Vec::new();
    for items in by_category.values() {
        for raw in items {
            if let Some(unique) = parse_unique(game, raw, bases) {
                uniques.push(unique);
            }
        }
    }
    Ok(uniques)
}

fn write_tables(
    bundle_path: &Path,
    original_bytes: &[u8],
    uniques: &[UniqueItemDef],
    rares: &[RareTemplateDef],
    viscera: &[RareTemplateDef],
    foulborn: &[FoulbornModDef],
) -> Result<(), String> {
    let mut data: Value = serde_json::from_slice(original_bytes)
        .map_err(|err| format!("invalid JSON in {}: {err}", bundle_path.display()))?;
    let object = data
        .as_object_mut()
        .ok_or_else(|| "game data is not a JSON object".to_owned())?;
    object.insert(
        "uniques".to_owned(),
        serde_json::to_value(uniques).map_err(|err| format!("failed to encode uniques: {err}"))?,
    );
    object.insert(
        "rares".to_owned(),
        serde_json::to_value(rares).map_err(|err| format!("failed to encode rares: {err}"))?,
    );
    if viscera.is_empty() {
        object.remove("viscera");
    } else {
        object.insert(
            "viscera".to_owned(),
            serde_json::to_value(viscera)
                .map_err(|err| format!("failed to encode viscera: {err}"))?,
        );
    }
    object.insert(
        "foulborn".to_owned(),
        serde_json::to_value(foulborn)
            .map_err(|err| format!("failed to encode foulborn: {err}"))?,
    );
    data.sort_all_objects();
    let text = serde_json::to_string(&data)
        .map_err(|err| format!("failed to serialize game data: {err}"))?;
    replace_file_atomic(bundle_path, &text)
}
