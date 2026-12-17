//! Store commands of the Import/Export tab: imports, comparisons, game data, and build settings.

use std::path::Path;

use gpui::Context;
use pob_app::ImportTarget;
use pob_core::Game;
use pob_workbench::BuildImportSummary;
use pob_workbench::edit::party::PartyEdit;

use super::{ActionOutcome, WorkbenchStore};
use crate::header::game_metadata::game_label;

/// The name that upstream gives a build that the import box adds to the Compare tab.
const COMPARISON_LABEL: &str = "Imported comparison";

/// The notice after an import, as the status line of upstream.
#[must_use]
pub(crate) fn import_notice(summary: &BuildImportSummary) -> String {
    let name = summary
        .ascend_class_name
        .as_deref()
        .or(summary.class_name.as_deref())
        .unwrap_or("build");
    let state = if summary.evaluated {
        "calculated"
    } else {
        "not calculated: load game data"
    };
    format!(
        "Imported {} {name}, level {} ({state}).",
        game_label(summary.game),
        summary.level
    )
}

impl WorkbenchStore {
    /// Imports a build code, XML, or downloaded build to `target`. `import_link` is the build
    /// site link that it came from.
    pub fn import_build(
        &mut self,
        input: String,
        target: ImportTarget,
        import_link: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.run_action(
            move |workbench| {
                let summary = workbench.import_build_to(&input, target, import_link.as_deref())?;
                Ok(ActionOutcome {
                    notice: Some(import_notice(&summary)),
                    replaces_build: true,
                    imported: Some(summary.evaluated),
                    ..ActionOutcome::default()
                })
            },
            cx,
        );
    }

    /// Adds a build code or XML to the Compare tab as upstream "Import as comparison" does, then
    /// calls `on_added(ok, cx)`.
    pub fn add_imported_comparison(
        &mut self,
        input: String,
        on_added: impl FnOnce(bool, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.run_action_then(
            move |workbench| {
                workbench.add_compared_build(&input, COMPARISON_LABEL)?;
                Ok(ActionOutcome::default())
            },
            on_added,
            cx,
        );
    }

    /// Loads the game data of `game` from `dir`.
    pub fn load_game_data(&mut self, game: Game, dir: String, cx: &mut Context<Self>) {
        self.run_action(
            move |workbench| {
                let status = workbench.load_game_data(game, Path::new(&dir))?;
                Ok(ActionOutcome {
                    status: Some(status),
                    notice: Some(format!("Loaded {} game data.", game_label(game))),
                    ..ActionOutcome::default()
                })
            },
            cx,
        );
    }

    /// Sets whether a save exports the buffs of the build for party members ("Export Support").
    pub fn set_export_support(&mut self, value: bool, cx: &mut Context<Self>) {
        self.run_edit(
            move |workbench| workbench.edit_party(PartyEdit::ExportSupport { value }),
            cx,
        );
    }

    /// Sets whether an item slot without a note gets generated item text in build planner files.
    pub fn set_planner_generated_item_text(&mut self, on: bool, cx: &mut Context<Self>) {
        self.run_edit(
            move |workbench| workbench.set_build_planner_generated_item_text(on),
            cx,
        );
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use pob_core::Game;
    use pob_workbench::BuildImportSummary;

    use super::import_notice;

    fn summary(ascendancy: Option<&str>, evaluated: bool) -> BuildImportSummary {
        BuildImportSummary {
            game: Game::Poe2,
            class_name: Some("Witch".to_owned()),
            ascend_class_name: ascendancy.map(str::to_owned),
            level: 90,
            evaluated,
            stats: BTreeMap::new(),
            warnings: Vec::new(),
        }
    }

    #[test]
    fn names_the_game_class_level_and_calculation() {
        assert_eq!(
            import_notice(&summary(Some("Infernalist"), true)),
            "Imported PoE 2 Infernalist, level 90 (calculated)."
        );
        assert_eq!(
            import_notice(&summary(None, false)),
            "Imported PoE 2 Witch, level 90 (not calculated: load game data)."
        );
    }
}
