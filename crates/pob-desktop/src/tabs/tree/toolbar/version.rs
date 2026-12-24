//! Tree version selector, older-version convert banner, and conversion confirmation/result modals.

use std::rc::Rc;

use gpui::{
    App, Context, Entity, IntoElement, ParentElement, Styled, Subscription, WeakEntity, div,
    prelude::*, px,
};
use pob_build::{TreeVersionOption, TreeVersions};
use rubigo::{Button, Modal, Select, SelectEvent, Theme};

use super::{clear_select_labels, compact_above_select, sync_select_labels};
use crate::session::{EditOutcome, SessionController};

const CONVERT_WARNING: &str =
    "Warning: some or all of the passives may be de-allocated due to changes in the tree.";

/// State of the tree version selector and conversion dialogs.
pub(crate) struct TreeVersionState {
    select: Entity<Select>,
    versions: Option<TreeVersions>,
    last_labels: Vec<String>,
    pending_convert: Option<TreeVersionOption>,
    confirm_convert_all: bool,
    converted_label: Option<String>,
    _subscription: Subscription,
}

impl TreeVersionState {
    /// Creates the tree version controls of the bar under the tree.
    pub(crate) fn new<V: 'static>(access: fn(&mut V) -> &mut Self, cx: &mut Context<V>) -> Self {
        let select = compact_above_select("tree-version-select", "Tree version", cx);
        Self::with_select(select, access, cx)
    }

    /// Creates a tree version drop-down that opens below, as the Compare tab header has it.
    pub(crate) fn header<V: 'static>(
        id: &'static str,
        aria_label: &'static str,
        access: fn(&mut V) -> &mut Self,
        cx: &mut Context<V>,
    ) -> Self {
        let select = cx.new(|cx| {
            Select::new(id, Vec::new(), cx)
                .aria_label(aria_label)
                .compact()
        });
        Self::with_select(select, access, cx)
    }

    fn with_select<V: 'static>(
        select: Entity<Select>,
        access: fn(&mut V) -> &mut Self,
        cx: &mut Context<V>,
    ) -> Self {
        let subscription = cx.subscribe(&select, move |view, _, event, cx| {
            if let SelectEvent::Change(index) = *event {
                let state = access(view);
                if let Some(versions) = state.versions.clone()
                    && let Some(chosen) = versions.options.get(index).cloned()
                    && chosen.version != versions.active
                {
                    // Restore trigger to active version until the user confirms conversion.
                    let active_ix = versions
                        .options
                        .iter()
                        .position(|o| o.version == versions.active);
                    state
                        .select
                        .update(cx, |s, cx| s.set_selected(active_ix, cx));
                    state.pending_convert = Some(chosen);
                    cx.notify();
                }
            }
        });
        Self {
            select,
            versions: None,
            last_labels: Vec::new(),
            pending_convert: None,
            confirm_convert_all: false,
            converted_label: None,
            _subscription: subscription,
        }
    }

    /// The label of the version in the open `Tree Converted` dialog.
    #[cfg(test)]
    pub(crate) fn converted_label(&self) -> Option<&str> {
        self.converted_label.as_deref()
    }

    #[must_use]
    pub(crate) const fn has_open_modal(&self) -> bool {
        self.pending_convert.is_some() || self.confirm_convert_all || self.converted_label.is_some()
    }

    /// The drop-down, when the build has tree versions.
    pub(crate) fn select(&self) -> Option<&Entity<Select>> {
        self.versions.as_ref().map(|_| &self.select)
    }

    /// Synchronizes available tree versions from the active build.
    pub(crate) fn sync(&mut self, versions: Option<&TreeVersions>, cx: &mut App) {
        self.versions = versions.cloned();
        let Some(versions) = versions else {
            clear_select_labels(&self.select, &mut self.last_labels, cx);
            return;
        };
        let labels: Vec<String> = versions.options.iter().map(|o| o.label.clone()).collect();
        let selected = versions
            .options
            .iter()
            .position(|o| o.version == versions.active);
        sync_select_labels(&self.select, &mut self.last_labels, labels, selected, cx);
    }

    /// The versions, when the active spec is of an older tree.
    fn older_versions(&self) -> Option<&TreeVersions> {
        self.versions
            .as_ref()
            .filter(|versions| versions.is_older())
    }

    /// The display of `version` in the drop-down.
    fn label(&self, version: &str) -> String {
        self.versions
            .iter()
            .flat_map(|versions| &versions.options)
            .find(|o| o.version == version)
            .map_or_else(|| version.to_owned(), |o| o.label.clone())
    }

    /// Renders `Version:` + select dropdown inside `.tree-toolbar`, or `None` when unavailable.
    pub(crate) fn render_select(&self, cx: &App) -> Option<impl IntoElement> {
        self.versions.as_ref()?;
        let theme = Theme::get(cx);
        Some(
            div()
                .flex()
                .items_center()
                .gap(px(5.))
                .child(
                    div()
                        .text_size(theme.text.compact)
                        .text_color(theme.colors.text)
                        .child("Version:"),
                )
                .child(div().w(px(74.)).child(self.select.clone())),
        )
    }

    /// Renders the older-tree conversion bar above `.tree-toolbar` when `active != target`.
    pub(crate) fn render_convert_bar<V: 'static>(
        &self,
        session: Entity<SessionController>,
        access: fn(&mut V) -> &mut Self,
        cx: &Context<V>,
    ) -> Option<impl IntoElement> {
        let versions = self.older_versions()?;
        let label = self.label(&versions.target);
        // Upstream converts to the variant of the active spec but labels the button with the
        // target tree.
        let convert_target = versions.convert_target.clone();
        let converted_label = self.label(&convert_target);
        let theme = Theme::get(cx);
        let convert_entity = cx.entity().downgrade();
        let all_entity = cx.entity().downgrade();

        Some(
            div()
                .id("tree-convert-bar")
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.))
                .px(px(8.))
                .py(px(4.))
                .bg(theme.colors.surface)
                .border_t_1()
                .border_color(theme.colors.hairline)
                .text_size(theme.text.compact)
                .text_color(theme.colors.text)
                .child("This is an older tree version, which may not be fully compatible with the current game version.")
                .child(
                    Button::new("tree-convert-target", format!("Convert to {label}"))
                        .compact()
                        .text_size(theme.text.compact)
                        .on_click(move |_, _, cx| {
                            copy_and_convert(
                                &session,
                                convert_target.clone(),
                                converted_label.clone(),
                                convert_entity.clone(),
                                access,
                                cx,
                            );
                        }),
                )
                .child(
                    Button::new("tree-convert-all", format!("Convert all trees to {label}"))
                        .compact()
                        .text_size(theme.text.compact)
                        .on_click(move |_, _, cx| {
                            let _ = all_entity.update(cx, |view, cx| {
                                access(view).confirm_convert_all = true;
                                cx.notify();
                            });
                        }),
                ),
        )
    }

    /// Renders any active conversion modal (`ConvertVersionModal`, `ConvertAllModal`, or
    /// `TreeConvertedModal`).
    pub(crate) fn render_modals<V: 'static>(
        &self,
        session: &Entity<SessionController>,
        access: fn(&mut V) -> &mut Self,
        cx: &Context<V>,
    ) -> Option<gpui::AnyElement> {
        if let Some(modal) = self.render_convert_modal(convert_in(session), access, cx) {
            return Some(modal);
        }
        if self.confirm_convert_all
            && let Some(versions) = self.older_versions()
        {
            return Some(render_convert_all_modal(
                versions.target.clone(),
                &self.label(&versions.target),
                session,
                access,
                cx,
            ));
        }
        if let Some(label) = &self.converted_label {
            return Some(render_converted_modal(label, access, cx));
        }
        None
    }
}

/// The conversion of the active spec of the active build of `session`.
fn convert_in(session: &Entity<SessionController>) -> ConvertSpec {
    let session = session.clone();
    Rc::new(move |version, keep_original, cx| {
        session.update(cx, |session, cx| {
            session.run_edit(
                move |session| session.convert_tree_spec(&version, keep_original),
                cx,
            );
        });
    })
}

/// Copies the active spec and converts the copy to `version`. `Tree Converted` opens only after
/// the session applied the edit; a failure shows the error banner.
pub(crate) fn copy_and_convert<V: 'static>(
    session: &Entity<SessionController>,
    version: String,
    label: String,
    owner: WeakEntity<V>,
    access: fn(&mut V) -> &mut TreeVersionState,
    cx: &mut App,
) {
    session.update(cx, |session, cx| {
        session.run_edit_then(
            move |session| session.convert_tree_spec(&version, true),
            move |outcome, session, cx| match outcome {
                EditOutcome::Applied => {
                    let _ = owner.update(cx, |view, cx| {
                        access(view).converted_label = Some(label);
                        cx.notify();
                    });
                }
                EditOutcome::Failed(message) => session.set_error(message, cx),
                EditOutcome::Dropped => {}
            },
            cx,
        );
    });
}

impl TreeVersionState {
    /// The `Convert to Version` question after a pick of another version. `convert` converts the
    /// active spec of the build of the drop-down.
    pub(crate) fn render_convert_modal<V: 'static>(
        &self,
        convert: ConvertSpec,
        access: fn(&mut V) -> &mut Self,
        cx: &Context<V>,
    ) -> Option<gpui::AnyElement> {
        let target = self.pending_convert.as_ref()?;
        Some(render_convert_modal(target, convert, access, cx))
    }
}

/// Converts the active spec of a build to a tree version: `(version, keep_original)`.
pub(crate) type ConvertSpec = Rc<dyn Fn(String, bool, &mut App)>;

fn render_convert_modal<V: 'static>(
    target: &TreeVersionOption,
    convert: ConvertSpec,
    access: fn(&mut V) -> &mut TreeVersionState,
    cx: &Context<V>,
) -> gpui::AnyElement {
    let label = &target.label;
    let version_replace = target.version.clone();
    let version_copy = target.version.clone();
    let close_entity = cx.entity().downgrade();
    let cancel_entity = cx.entity().downgrade();
    let replace_entity = cx.entity().downgrade();
    let copy_entity = cx.entity().downgrade();
    let convert_copy = Rc::clone(&convert);

    Modal::new(
        "convert-version-modal",
        format!("Convert to Version {label}"),
    )
    .close_button(false)
    .on_close(move |_, cx| {
        let _ = close_entity.update(cx, |view, cx| {
            access(view).pending_convert = None;
            cx.notify();
        });
    })
    .child(div().child(CONVERT_WARNING))
    .child(
        div()
            .flex()
            .flex_col()
            .child("Convert will replace your current tree.")
            .child("Copy + Convert will backup your current tree."),
    )
    .footer(
        Button::new("convert-replace", "Convert").on_click(move |_, _, cx| {
            convert(version_replace.clone(), false, cx);
            let _ = replace_entity.update(cx, |view, cx| {
                access(view).pending_convert = None;
                cx.notify();
            });
        }),
    )
    .footer(
        Button::new("convert-copy", "Copy + Convert").on_click(move |_, _, cx| {
            convert_copy(version_copy.clone(), true, cx);
            let _ = copy_entity.update(cx, |view, cx| {
                access(view).pending_convert = None;
                cx.notify();
            });
        }),
    )
    .footer(
        Button::new("convert-cancel", "Cancel").on_click(move |_, _, cx| {
            let _ = cancel_entity.update(cx, |view, cx| {
                access(view).pending_convert = None;
                cx.notify();
            });
        }),
    )
    .into_any_element()
}

fn render_convert_all_modal<V: 'static>(
    target_version: String,
    label: &str,
    session: &Entity<SessionController>,
    access: fn(&mut V) -> &mut TreeVersionState,
    cx: &Context<V>,
) -> gpui::AnyElement {
    let close_entity = cx.entity().downgrade();
    let cancel_entity = cx.entity().downgrade();
    let ok_entity = cx.entity().downgrade();
    let confirm_session = session.clone();

    Modal::new(
        "convert-all-versions-modal",
        format!("Convert all to Version {label}"),
    )
    .close_button(false)
    .on_close(move |_, cx| {
        let _ = close_entity.update(cx, |view, cx| {
            access(view).confirm_convert_all = false;
            cx.notify();
        });
    })
    .child(div().child(CONVERT_WARNING))
    .child(
        div()
            .flex()
            .flex_col()
            .child(format!(
                "Convert will replace all trees that are not Version {label}."
            ))
            .child("This action cannot be undone."),
    )
    .footer(
        Button::new("convert-all-confirm", "Convert").on_click(move |_, _, cx| {
            let version = target_version.clone();
            confirm_session.update(cx, |session, cx| {
                session.run_edit(move |session| session.convert_all_tree_specs(&version), cx);
            });
            let _ = ok_entity.update(cx, |view, cx| {
                access(view).confirm_convert_all = false;
                cx.notify();
            });
        }),
    )
    .footer(
        Button::new("convert-all-cancel", "Cancel").on_click(move |_, _, cx| {
            let _ = cancel_entity.update(cx, |view, cx| {
                access(view).confirm_convert_all = false;
                cx.notify();
            });
        }),
    )
    .into_any_element()
}

fn render_converted_modal<V: 'static>(
    label: &str,
    access: fn(&mut V) -> &mut TreeVersionState,
    cx: &Context<V>,
) -> gpui::AnyElement {
    let close_entity = cx.entity().downgrade();
    let ok_entity = cx.entity().downgrade();

    Modal::new("tree-converted-modal", "Tree Converted")
        .close_button(false)
        .on_close(move |_, cx| {
            let _ = close_entity.update(cx, |view, cx| {
                access(view).converted_label = None;
                cx.notify();
            });
        })
        .child(
            div()
                .flex()
                .flex_col()
                .child(format!("The tree has been converted to {label}."))
                .child(
                    "Note that some or all of the passives may have been de-allocated due to changes in the tree.",
                ),
        )
        .child(div().child(
            "You can switch back to the old tree using the tree selector at the bottom left.",
        ))
        .footer(Button::new("tree-converted-ok", "Ok").primary().on_click(move |_, _, cx| {
            let _ = ok_entity.update(cx, |view, cx| {
                access(view).converted_label = None;
                cx.notify();
            });
        }))
        .into_any_element()
}
