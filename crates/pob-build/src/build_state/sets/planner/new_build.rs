//! A new build from build planner files. Each file is a loadout: a passive tree, a skill set, and
//! an item set with the same title.

use pob_core::Game;
use pob_core::build_xml::ItemSet;
use serde_json::Value;

use super::{items, settle_spec, skills, tree, wire};
use crate::build_state::open_build::blank_build;
use crate::build_state::sets::spec_class_names;
use crate::evaluate::active_spec;
use crate::{BuildError, BuildInput, GameData, ImportWarning, PassiveAttribute, SetKind};

/// Whether `text` is a planner file, or the planner files of one build.
pub(crate) fn is_planner_build(text: &str) -> bool {
    wire::is_json(text) && wire::parse_files(text).is_ok()
}

/// Makes a `PoE` 2 build of the planner files in `text`. The file with the most passives is the
/// active loadout, because the other files of a guide are the way to it. `class` is the ID of the
/// class for a tree that two classes can have, when the file has no ascendancy.
///
/// # Errors
///
/// Returns an error if a file is invalid or the modifier parser of the game data is not of `PoE` 2.
pub(crate) fn planner_build(
    text: &str,
    game_data: &GameData,
    class: Option<u32>,
) -> Result<BuildInput, BuildError> {
    let files = wire::parse_files(text)?;
    let parser = game_data.poe2_parser()?;
    let mut doc = blank_build(Game::Poe2, Some(game_data));
    doc.specs.clear();
    doc.skill_sets.clear();
    doc.item_sets.clear();
    let titles = titles(&files);
    let mut warnings = Warnings::default();
    for ((index, file), (id, title)) in files.iter().enumerate().zip((1..).zip(&titles.loadouts)) {
        // The files of one build have one class.
        let first = active_spec(&doc).and_then(|spec| spec.class_id);
        let (mut spec, report) = tree::read(first.or(class), &game_data.tree, file);
        spec.title = Some(title.clone());
        let undecided: Vec<u32> = (report.attributes.iter())
            .filter(|(_, attribute)| attribute.is_none())
            .map(|(&id, _)| id)
            .collect();
        doc.specs.push(spec);
        let mut tree_warnings = settle_spec(&mut doc, index, game_data, report);
        let nodes = &doc.specs[index].nodes;
        let undecided = undecided.iter().filter(|id| nodes.contains(id)).count();
        if undecided != 0 {
            tree_warnings.push(format!(
                "The file has no attribute for {undecided} attribute passive(s). They give {}.",
                PassiveAttribute::default().name()
            ));
        }
        let (mut skill_set, unknown_gems) = skills::read(&doc, &game_data.data, file, id);
        skill_set.title = Some(title.clone());
        doc.skill_sets.push(skill_set);
        let mut item_set = ItemSet {
            id,
            title: Some(title.clone()),
            ..ItemSet::default()
        };
        let item_warnings =
            items::read(&game_data.data, parser, file, &mut item_set, &mut doc.items);
        doc.item_sets.push(item_set);
        warnings.add(title, SetKind::TreeSpec, tree_warnings);
        warnings.add(title, SetKind::SkillSet, unknown_gems);
        warnings.add(title, SetKind::ItemSet, item_warnings);
    }
    let largest = (1..)
        .zip(&doc.specs)
        .max_by_key(|(_, spec)| spec.nodes.len())
        .map_or(1, |(id, _)| id);
    doc.active_spec = largest;
    doc.active_skill_set = largest;
    doc.active_item_set = largest;
    let active = active_spec(&doc).and_then(|spec| spec_class_names(&game_data.tree, spec));
    if let Some((class, ascendancy)) = active {
        doc.meta.class_name = Some(class);
        doc.meta.ascend_class_name = ascendancy;
    }
    doc.notes = notes(&files[0], &titles.build);
    Ok(BuildInput {
        doc,
        warnings: warnings.into_lines(files.len()),
    })
}

/// The warnings of all loadouts. The same warning of several loadouts is one line.
#[derive(Default)]
struct Warnings<'a>(Vec<(ImportWarning, Vec<&'a str>)>);

impl<'a> Warnings<'a> {
    fn add(&mut self, loadout: &'a str, part: SetKind, texts: Vec<String>) {
        for text in texts {
            let warning = ImportWarning { part, text };
            match self.0.iter_mut().find(|(known, _)| *known == warning) {
                Some((_, loadouts)) => loadouts.push(loadout),
                None => self.0.push((warning, vec![loadout])),
            }
        }
    }

    fn into_lines(self, loadout_count: usize) -> Vec<ImportWarning> {
        self.0
            .into_iter()
            .map(|(mut warning, loadouts)| {
                if loadouts.len() != loadout_count {
                    warning.text = format!("{}: {}", loadouts.join(", "), warning.text);
                }
                warning
            })
            .collect()
    }
}

struct Titles {
    build: String,
    /// A different title for each file.
    loadouts: Vec<String>,
}

/// Splits file names such as `Endgame - Ice Monk` and `Leveling - Ice Monk` into the name of the
/// build and the name of each loadout.
fn titles(files: &[Value]) -> Titles {
    let names: Vec<_> = (1..)
        .zip(files)
        .map(|(number, file)| wire::title(file).unwrap_or_else(|| format!("Loadout {number}")))
        .collect();
    let (build, stages) = split_names(&names)
        .unwrap_or_else(|| (&names[0], names.iter().map(String::as_str).collect()));
    let mut loadouts: Vec<String> = Vec::new();
    for stage in stages {
        let unique = std::iter::once(stage.to_owned())
            .chain((2..=names.len()).map(|number| format!("{stage} ({number})")))
            .find(|title| !loadouts.contains(title));
        loadouts.extend(unique);
    }
    Titles {
        build: build.to_owned(),
        loadouts,
    }
}

/// The build name that ends each of several names, and what is before it. Sites cut long names, so
/// a name can have only the start of the build name.
fn split_names(names: &[String]) -> Option<(&str, Vec<&str>)> {
    let (first, rest) = names.split_first().filter(|(_, rest)| !rest.is_empty())?;
    splits(first).find_map(|(stage, mut build)| {
        let mut stages = vec![stage];
        for name in rest {
            let (stage, end) =
                splits(name).find(|(_, end)| end.starts_with(build) || build.starts_with(end))?;
            build = if end.len() > build.len() { end } else { build };
            stages.push(stage);
        }
        Some((build, stages))
    })
}

/// Each way to split a name at a ` - ` into two parts with text.
fn splits(name: &str) -> impl Iterator<Item = (&str, &str)> {
    name.match_indices(" - ")
        .map(|(at, dash)| (name[..at].trim(), name[at + dash.len()..].trim()))
        .filter(|(stage, build)| !stage.is_empty() && !build.is_empty())
}

/// The name, author, link, and description of the build.
fn notes(file: &Value, name: &str) -> Option<String> {
    let member = |key: &str| {
        file[key]
            .as_str()
            .map(wire::strip_markup)
            .map(|text| text.trim().to_owned())
            .filter(|text| !text.is_empty())
    };
    let mut lines = vec![name.to_owned()];
    lines.extend(member("author").map(|author| format!("Author: {author}")));
    lines.extend(member("link"));
    if let Some(description) = member("description") {
        lines.push(String::new());
        lines.push(description);
    }
    Some(lines.join("\n")).filter(|text| !text.is_empty())
}
