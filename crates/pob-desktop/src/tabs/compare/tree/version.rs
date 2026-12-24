//! The tree version drop-down of a build of the Tree view, and the question before a conversion.

use std::rc::Rc;

use gpui::{App, Context, Entity, IntoElement, ParentElement, Styled, Subscription, div};
use pob_build::{TreeVersionOption, TreeVersions};
use rubigo::{Button, Modal, Select, SelectEvent};

use crate::tabs::tree::toolbar::{clear_select_labels, empty_select, sync_select_labels};

const CONVERT_WARNING: &str =
    "Warning: some or all of the passives may be de-allocated due to changes in the tree.";

/// State of a tree version drop-down and its question.
pub(super) struct TreeVersionState {
    select: Entity<Select>,
    versions: Option<TreeVersions>,
    last_labels: Vec<String>,
    pending_convert: Option<TreeVersionOption>,
    _subscription: Subscription,
}

impl TreeVersionState {
    pub(super) fn new<V: 'static>(
        id: &'static str,
        aria_label: &'static str,
        access: fn(&mut V) -> &mut Self,
        cx: &mut Context<V>,
    ) -> Self {
        let select = empty_select(id, aria_label, cx);
        select.update(cx, |select, cx| select.set_compact(true, cx));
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
            _subscription: subscription,
        }
    }

    #[must_use]
    pub(super) const fn has_open_modal(&self) -> bool {
        self.pending_convert.is_some()
    }

    /// The drop-down, when the build has tree versions.
    pub(super) fn select(&self) -> Option<&Entity<Select>> {
        self.versions.as_ref().map(|_| &self.select)
    }

    /// Synchronizes available tree versions from the active build.
    pub(super) fn sync(&mut self, versions: Option<&TreeVersions>, cx: &mut App) {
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

    /// The `Convert to Version` question after a pick of another version. `convert` converts the
    /// active spec of the build of the drop-down.
    pub(super) fn render_convert_modal<V: 'static>(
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
pub(super) type ConvertSpec = Rc<dyn Fn(String, bool, &mut App)>;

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
