//! The update of a tree of an older game version.

use gpui::{Context, IntoElement, Styled};
use pob_session::BuildView;
use rubigo::{Button, IconName};

use crate::session::EditOutcome;
use crate::tabs::tree::TreeTab;
use crate::widgets::colors;

impl TreeTab {
    /// The button that updates a tree of an older game version.
    pub(crate) fn render_update_button(
        build: &BuildView,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let versions = build.sets.tree_versions.as_ref()?;
        if !versions.is_older() {
            return None;
        }
        let target = versions.label(&versions.target);
        let active = versions.label(&versions.active);
        Some(
            Button::new("tree-update", format!("Update to {target}"))
                .icon(IconName::History)
                .text_color(colors::warn())
                .tooltip(format!("This tree is for version {active} of the game"))
                .on_click(cx.listener(|tab, _, _, cx| tab.update_tree(cx))),
        )
    }

    /// Updates a copy of the active tree to the current version of the game. The old tree stays
    /// in the build.
    pub(crate) fn update_tree(&self, cx: &mut Context<Self>) {
        let versions = self
            .session
            .read(cx)
            .build()
            .and_then(|build| build.sets.tree_versions.as_ref())
            .filter(|versions| versions.is_older());
        let Some(versions) = versions else {
            return;
        };
        let version = versions.convert_target.clone();
        let label = versions.label(&version).to_owned();
        self.session.update(cx, |session, cx| {
            session.run_edit_then(
                move |session| session.convert_tree_spec(&version, true),
                move |outcome, session, cx| match outcome {
                    EditOutcome::Applied => session.set_notice(
                        format!(
                            "The tree is now version {label}.\nPassives that the new version does \
                             not have are gone. Your old tree is still in the list of trees."
                        ),
                        cx,
                    ),
                    EditOutcome::Failed(message) => session.set_error(message, cx),
                    EditOutcome::Dropped => {}
                },
                cx,
            );
        });
    }
}
