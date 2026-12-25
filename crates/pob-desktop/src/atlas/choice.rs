//! The popup of an allocated atlas choice node: pick an option, clear the choice, or refund the
//! node.

use gpui::{AnyElement, Context, Focusable, IntoElement, ParentElement, Styled, Window, div, px};
use pob_build::atlas::AtlasLoadout;
use pob_data_gen::tree::atlas::AtlasTreeData;
use rubigo::Button;

use super::workspace::AtlasWorkspace;
use crate::widgets::passive_tooltip::choice_popup::{
    ChoiceLine, ChoicePopup, ChoiceRow, ChoiceState,
};

/// One option of a choice node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChoiceOption {
    /// The effect that the atlas tree saves for this option.
    pub effect_id: u32,
    /// The name of the node with this option.
    pub name: String,
    /// The stat lines of this option.
    pub stats: Vec<String>,
}

/// The allocated choice node that the popup shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChoiceTarget {
    /// The choice node.
    pub node_id: u32,
    /// The name of the node.
    pub name: String,
    /// The options of the node.
    pub options: Vec<ChoiceOption>,
    /// The chosen effect, if any.
    pub chosen: Option<u32>,
}

impl ChoiceTarget {
    /// The choice of node `id` in `loadout`. `None` when the node has no options.
    pub(crate) fn of(tree: &AtlasTreeData, loadout: &AtlasLoadout, id: u32) -> Option<Self> {
        let node = tree.tree.node(id)?;
        if node.variants.is_empty() {
            return None;
        }
        let options = node
            .variants
            .iter()
            .map(|variant| ChoiceOption {
                effect_id: variant.effect_id,
                name: if variant.name.is_empty() {
                    node.name.clone()
                } else {
                    variant.name.clone()
                },
                stats: variant.stats.clone(),
            })
            .collect();
        Some(Self {
            node_id: id,
            name: node.name.clone(),
            options,
            chosen: loadout.choices.get(&id).copied(),
        })
    }
}

impl ChoiceTarget {
    fn rows(&self) -> Vec<ChoiceRow> {
        let row = |option: &ChoiceOption| ChoiceRow {
            name: (option.name != self.name).then(|| option.name.clone()),
            lines: option
                .stats
                .iter()
                .map(|line| ChoiceLine {
                    text: line.clone(),
                    supported: true,
                })
                .collect(),
            state: if self.chosen == Some(option.effect_id) {
                ChoiceState::Chosen
            } else {
                ChoiceState::Free
            },
        };
        self.options.iter().map(row).collect()
    }
}

impl AtlasWorkspace {
    /// The node of the open choice popup and its options.
    #[must_use]
    pub fn choice_target(&self) -> Option<&ChoiceTarget> {
        self.choice.as_ref()
    }

    /// Shows the choice popup of `target`, or closes it.
    pub(crate) fn set_choice_target(
        &mut self,
        target: Option<ChoiceTarget>,
        cx: &mut Context<Self>,
    ) {
        if self.choice == target {
            return;
        }
        let node = target.as_ref().map(|target| target.node_id);
        self.choice = target;
        if let Some(canvas) = &self.canvas {
            canvas.update(cx, |canvas, cx| canvas.set_popup_node(node, cx));
        }
        cx.notify();
    }

    /// Chooses `effect_id` on the node of the choice popup, or clears it, and closes the popup.
    pub fn choose(&mut self, effect_id: Option<u32>, cx: &mut Context<Self>) {
        let Some(target) = self.choice.clone() else {
            return;
        };
        self.set_choice_target(None, cx);
        if target.chosen != effect_id {
            self.controller.update(cx, |controller, cx| {
                controller.set_choice(target.node_id, effect_id, cx);
            });
        }
    }

    /// Refunds the node of the choice popup and closes the popup.
    pub fn refund_choice_node(&mut self, cx: &mut Context<Self>) {
        let Some(node_id) = self.choice.as_ref().map(|target| target.node_id) else {
            return;
        };
        self.set_choice_target(None, cx);
        self.controller
            .update(cx, |controller, cx| controller.refund(node_id, cx));
    }

    /// Focuses the canvas, since the focused row goes away with the popup.
    fn focus_canvas(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(canvas) = &self.canvas {
            window.focus(&canvas.focus_handle(cx), cx);
        }
    }

    pub(super) fn render_choice(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let target = self.choice.as_ref()?;
        let (bounds, art) = self.canvas.as_ref()?.read(cx).popup_place(target.node_id)?;
        let effects: Vec<u32> = target.options.iter().map(|o| o.effect_id).collect();
        let (picker, closer) = (cx.entity(), cx.weak_entity());
        let footer = div()
            .flex()
            .justify_end()
            .gap(px(8.))
            .child(
                Button::new("atlas-choice-clear", "Clear choice")
                    .disabled(target.chosen.is_none())
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.focus_canvas(window, cx);
                        this.choose(None, cx);
                    })),
            )
            .child(
                Button::new("atlas-choice-refund", "Refund")
                    .danger()
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.focus_canvas(window, cx);
                        this.refund_choice_node(cx);
                    })),
            );
        let popup = ChoicePopup::new(
            "atlas-choice",
            target.name.clone(),
            target.rows(),
            bounds,
            move |index, window: &mut Window, cx| {
                let effect = effects.get(index).copied();
                picker.update(cx, |this, cx| {
                    this.focus_canvas(window, cx);
                    this.choose(effect, cx);
                });
            },
            move |_, cx| {
                let _ = closer.update(cx, |this, cx| this.set_choice_target(None, cx));
            },
        )
        .art(art)
        .footer(Some(footer.into_any_element()));
        Some(popup.into_any_element())
    }
}
