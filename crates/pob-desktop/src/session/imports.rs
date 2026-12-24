//! Session controller commands of an import and of the share panel: imports, comparisons, and
//! build settings.

use gpui::Context;
use pob_build::ImportTarget;
use pob_session::BuildImportSummary;
use pob_session::edit::party::PartyEdit;

use super::{ActionOutcome, OpenedBuild, SessionController};
use crate::header::game_metadata::game_label;

/// The name that upstream gives a build that the import box adds to the Compare tab.
const COMPARISON_LABEL: &str = "Imported comparison";

/// A build that the user asked to import.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportRequest {
    /// Share code or XML.
    pub code: String,
    /// Where the build goes.
    pub target: ImportTarget,
    /// The build site link that the build came from.
    pub import_link: Option<String>,
}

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
        "not calculated: game data unavailable"
    };
    let imported = format!(
        "Imported {} {name}, level {} ({state}).",
        game_label(summary.game),
        summary.level
    );
    std::iter::once(&imported)
        .chain(&summary.warnings)
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join("\n")
}

impl SessionController {
    /// Imports a build code, XML, or downloaded build to `target`. `import_link` is the build
    /// site link that it came from. A build for another game version asks to convert it first.
    pub fn import_build(
        &mut self,
        input: String,
        target: ImportTarget,
        import_link: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.run_open(
            true,
            move |session, old| {
                let summary =
                    session.import_build_to(&input, target, import_link.as_deref(), old)?;
                Ok((
                    (),
                    ActionOutcome {
                        notice: Some(import_notice(&summary)),
                        replaces_build: true,
                        opened: Some(OpenedBuild::Imported {
                            evaluated: summary.evaluated,
                        }),
                        ..ActionOutcome::default()
                    },
                ))
            },
            |_, _| {},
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
            move |session| {
                session.add_compared_build(&input, COMPARISON_LABEL)?;
                Ok(ActionOutcome::default())
            },
            on_added,
            cx,
        );
    }

    /// Sets whether a save exports the buffs of the build for party members ("Export Support").
    pub fn set_export_support(&mut self, value: bool, cx: &mut Context<Self>) {
        self.run_edit(
            move |session| session.edit_party(PartyEdit::ExportSupport { value }),
            cx,
        );
    }

    /// Sets whether an item slot without a note gets generated item text in build planner files.
    pub fn set_planner_generated_item_text(&mut self, on: bool, cx: &mut Context<Self>) {
        self.run_edit(
            move |session| session.set_build_planner_generated_item_text(on),
            cx,
        );
    }
}

#[cfg(test)]
mod tests {
    use pob_core::Game;
    use pob_session::BuildImportSummary;

    use super::import_notice;

    fn summary(ascendancy: Option<&str>, evaluated: bool) -> BuildImportSummary {
        BuildImportSummary {
            game: Game::Poe2,
            class_name: Some("Witch".to_owned()),
            ascend_class_name: ascendancy.map(str::to_owned),
            level: 90,
            evaluated,
            warnings: Vec::new(),
        }
    }

    #[test]
    fn lists_what_the_import_left_out() {
        let summary = BuildImportSummary {
            warnings: vec!["1 unknown gem was skipped.".to_owned()],
            ..summary(None, true)
        };
        assert_eq!(
            import_notice(&summary),
            "Imported PoE 2 Witch, level 90 (calculated).\n1 unknown gem was skipped."
        );
    }

    #[test]
    fn names_the_game_class_level_and_calculation() {
        assert_eq!(
            import_notice(&summary(Some("Infernalist"), true)),
            "Imported PoE 2 Infernalist, level 90 (calculated)."
        );
        assert_eq!(
            import_notice(&summary(None, false)),
            "Imported PoE 2 Witch, level 90 (not calculated: game data unavailable)."
        );
    }
}
