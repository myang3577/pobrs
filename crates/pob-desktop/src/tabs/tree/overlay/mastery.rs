//! Mastery effect picker modal with taken-effect filtering and debounced hover stat previews.

use std::collections::BTreeMap;
use std::time::Duration;

use gpui::{
    AnyElement, Context, Entity, IntoElement, ParentElement, Styled, Task, div, prelude::*, px,
};
use pob_build::NodeDiffPreview;
use pob_session::edit::tree_choices::TreeChoicePreview;
use pob_session::views::tree::nodes::{MasteryEffectView, TreeNodeView};
use rubigo::{FocusableRow, Theme};

use super::super::choices::{ModalContext, cancel_modal_button, closeable_modal};
use super::super::role::TreeEdits;
use crate::session::SessionController;
use crate::widgets::colors;
use crate::widgets::form::toggle_button::ToggleButton;
use crate::widgets::stat_deltas::render_stat_deltas;

const PREVIEW_DEBOUNCE: Duration = Duration::from_millis(80);

/// Returns all mastery effect IDs currently allocated on masteries other than `node_id`.
#[must_use]
pub(crate) fn effects_of_other_masteries(
    node_id: u32,
    mastery_effects: &BTreeMap<u32, u32>,
) -> Vec<u32> {
    mastery_effects
        .iter()
        .filter(|&(&id, _)| id != node_id)
        .map(|(_, &effect_id)| effect_id)
        .collect()
}

/// The effects of mastery `node` that the other masteries do not take: `taken`.
#[must_use]
pub(crate) fn free_effects<'a>(
    node: &'a TreeNodeView,
    taken: &[u32],
) -> Vec<&'a MasteryEffectView> {
    node.mastery_effects
        .iter()
        .filter(|effect| !taken.contains(&effect.id))
        .collect()
}

/// Active mastery selection dialog state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MasteryTarget {
    /// Mastery node ID.
    pub(crate) node_id: u32,
    /// Whether the mastery was already allocated when the modal opened.
    pub(crate) allocated: bool,
    /// Build generation when opened.
    pub(crate) generation: u64,
    /// Path to allocate when confirming an unallocated mastery.
    pub(crate) path: Vec<u32>,
    /// Allocation mode when opened.
    pub(crate) alloc_mode: u32,
    /// The build that the choice edits.
    pub(crate) edits: TreeEdits,
}

/// Manages the mastery selector modal and its debounced hover stat-diff preview.
#[derive(Default)]
pub(crate) struct MasterySelectorState {
    target: Option<MasteryTarget>,
    hovered_effect: Option<u32>,
    preview_key: Option<(u32, u32)>,
    preview: Option<NodeDiffPreview>,
    preview_task: Option<Task<()>>,
}

impl MasterySelectorState {
    #[must_use]
    pub(crate) const fn is_open(&self) -> bool {
        self.target.is_some()
    }

    #[must_use]
    pub(crate) const fn target(&self) -> Option<&MasteryTarget> {
        self.target.as_ref()
    }

    /// Opens the mastery selector for `target`, whose node has the free effects `free`. A node
    /// without a free effect has nothing to choose, so the selector stays closed.
    pub(crate) fn open(&mut self, target: MasteryTarget, free: &[&MasteryEffectView]) {
        if free.is_empty() {
            return;
        }
        self.target = Some(target);
        self.clear_preview();
    }

    /// Closes the modal and cancels any pending preview.
    pub(crate) fn close(&mut self) -> bool {
        let was_open = self.target.take().is_some();
        self.clear_preview();
        was_open
    }

    fn clear_preview(&mut self) {
        self.hovered_effect = None;
        self.preview_key = None;
        self.preview = None;
        self.preview_task = None;
    }

    /// Dismisses the modal if the build generation changed or the node's allocated state flipped.
    pub(crate) fn sync(
        &mut self,
        generation: u64,
        has_build: bool,
        is_allocated: impl Fn(u32) -> bool,
    ) {
        let Some(target) = &self.target else {
            return;
        };
        if !has_build
            || target.generation != generation
            || is_allocated(target.node_id) != target.allocated
        {
            self.close();
        }
    }

    /// Requests a debounced hover preview for `effect_id` on the open mastery node.
    pub(crate) fn hover_effect<V: 'static>(
        &mut self,
        effect_id: Option<u32>,
        active_effect: Option<u32>,
        show_diffs: bool,
        session: Entity<SessionController>,
        access: fn(&mut V) -> &mut Self,
        cx: &mut Context<V>,
    ) {
        self.hovered_effect = effect_id;
        let Some(node_id) = self.target.as_ref().map(|t| t.node_id) else {
            self.clear_preview();
            return;
        };
        let Some(effect_id) = effect_id.filter(|&id| show_diffs && Some(id) != active_effect)
        else {
            self.preview_key = None;
            self.preview = None;
            self.preview_task = None;
            return;
        };
        let key = (node_id, effect_id);
        if self.preview_key == Some(key) {
            return;
        }
        self.preview_key = Some(key);
        self.preview = None;
        let generation = session.read(cx).build_generation();
        self.preview_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PREVIEW_DEBOUNCE).await;
            let choice = TreeChoicePreview::Mastery { node_id, effect_id };
            let query = session.read_with(cx, |session, cx| {
                (session.build_generation() == generation)
                    .then(|| session.query(move |session| session.preview_tree_choice(&choice), cx))
            });
            let Some(query) = query else {
                return;
            };
            let Ok(diff) = query.await else {
                return;
            };
            let _ = this.update(cx, |view, cx| {
                let state = access(view);
                if state.preview_key == Some(key) {
                    state.preview = Some(diff);
                    cx.notify();
                }
            });
        }));
    }

    /// Renders the mastery selector modal when open and at least one free effect remains.
    pub(crate) fn render<V: 'static>(
        &self,
        node: &TreeNodeView,
        active_effect: Option<u32>,
        taken_effects: &[u32],
        show_diffs: bool,
        modal: ModalContext<'_, '_, V, Self>,
    ) -> Option<AnyElement> {
        let target = self.target.as_ref()?;
        let available = free_effects(node, taken_effects);
        if available.is_empty() {
            return None;
        }
        let list = self.render_effect_list(target, &available, active_effect, show_diffs, &modal);
        Some(
            closeable_modal(
                "mastery-selector-modal",
                node.name.clone(),
                false,
                modal.access,
                Self::close,
                modal.cx,
            )
            .child(list)
            .footer(cancel_modal_button(
                "mastery-cancel",
                modal.access,
                Self::close,
                modal.cx,
            ))
            .into_any_element(),
        )
    }

    fn render_effect_list<V: 'static>(
        &self,
        target: &MasteryTarget,
        available: &[&MasteryEffectView],
        active_effect: Option<u32>,
        show_diffs: bool,
        modal: &ModalContext<'_, '_, V, Self>,
    ) -> impl IntoElement {
        let theme = Theme::get(modal.cx);
        let preview_heading = if target.allocated {
            "Reallocating this node will give you:"
        } else {
            "Allocating this node will give you:"
        };
        let mut list = div().flex().flex_col().gap(px(5.));
        for &effect in available {
            let effect_id = effect.id;
            let show_preview = show_diffs
                && self.hovered_effect == Some(effect_id)
                && self.preview_key == Some((target.node_id, effect_id))
                && self.preview.as_ref().is_some_and(|p| !p.deltas.is_empty());
            let button = render_effect_button(
                effect,
                target,
                active_effect,
                show_diffs,
                modal.session,
                modal.access,
                theme,
                modal.cx,
            );
            let mut item = div().flex().flex_col().gap(px(2.)).child(button);
            if show_preview && let Some(diff) = &self.preview {
                item = item.child(render_effect_preview(preview_heading, diff, theme));
            }
            list = list.child(item);
        }
        list
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "Row builder wires hover preview and click selection."
)]
fn render_effect_button<V: 'static>(
    effect: &MasteryEffectView,
    target: &MasteryTarget,
    active_effect: Option<u32>,
    show_diffs: bool,
    session: &Entity<SessionController>,
    access: fn(&mut V) -> &mut MasterySelectorState,
    theme: &Theme,
    cx: &Context<V>,
) -> impl IntoElement {
    let effect_id = effect.id;
    let is_active = active_effect == Some(effect_id);
    let label = effect.stats.join(" / ");
    let click_entity = cx.entity().downgrade();
    let hover_entity = cx.entity().downgrade();
    let hover_session = session.clone();
    let target_clone = target.clone();

    div()
        .id(("mastery-effect-opt", effect_id))
        .toggle_button(is_active)
        .aria_label(label.clone())
        .w_full()
        .px(px(8.))
        .py(px(6.))
        .bg(if is_active {
            theme.colors.selection_fill
        } else {
            theme.controls.button.bg.normal
        })
        .border_1()
        .border_color(if is_active {
            theme.colors.accent_line
        } else {
            colors::border()
        })
        .text_size(theme.text.size)
        .text_color(if is_active {
            gpui::white()
        } else {
            theme.colors.text
        })
        .focusable_row(theme)
        .cursor_pointer()
        .hover(|style| style.bg(theme.controls.button.bg.hover))
        .on_hover(move |hovered, _, cx| {
            let hovered = *hovered;
            let _ = hover_entity.update(cx, |view, cx| {
                let next = hovered.then_some(effect_id);
                access(view).hover_effect(
                    next,
                    active_effect,
                    show_diffs,
                    hover_session.clone(),
                    access,
                    cx,
                );
                cx.notify();
            });
        })
        .on_click(move |_, _, cx| {
            let target = target_clone.clone();
            let _ = click_entity.update(cx, |view, cx| {
                access(view).close();
                cx.notify();
            });
            if !target.allocated {
                target
                    .edits
                    .allocate(target.node_id, target.path.clone(), target.alloc_mode, cx);
            }
            target.edits.set_mastery(target.node_id, effect_id, cx);
        })
        .child(label)
}

fn render_effect_preview(
    heading: &'static str,
    diff: &NodeDiffPreview,
    theme: &Theme,
) -> impl IntoElement {
    div()
        .pl(px(10.))
        .py(px(3.))
        .text_size(theme.text.small)
        .line_height(gpui::relative(1.25))
        .child(div().text_color(theme.colors.text_muted).child(heading))
        .children(render_stat_deltas(&diff.deltas))
}
