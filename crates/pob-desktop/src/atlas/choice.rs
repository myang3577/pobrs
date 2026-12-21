//! The choice dialog of an allocated atlas choice node: pick an option, clear the choice, or
//! refund the node.

use gpui::{
    AnyElement, Context, ElementId, FontWeight, IntoElement, ParentElement, Styled, div,
    prelude::*, px,
};
use pob_build::atlas::AtlasLoadout;
use pob_data_gen::tree::atlas::AtlasTreeData;
use rubigo::{Button, Modal, Theme};

use super::workspace::AtlasWorkspace;
use crate::widgets::colors;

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

/// The allocated choice node that the dialog shows.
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

impl AtlasWorkspace {
    /// The open choice dialog.
    #[must_use]
    pub fn choice_target(&self) -> Option<&ChoiceTarget> {
        self.choice.as_ref()
    }

    /// Chooses `effect_id` on the node of the choice dialog, or clears it, and closes the
    /// dialog.
    pub fn choose(&mut self, effect_id: Option<u32>, cx: &mut Context<Self>) {
        let Some(target) = self.choice.take() else {
            return;
        };
        self.controller.update(cx, |controller, cx| {
            controller.set_choice(target.node_id, effect_id, cx);
        });
        cx.notify();
    }

    /// Refunds the node of the choice dialog and closes the dialog.
    pub fn refund_choice_node(&mut self, cx: &mut Context<Self>) {
        let Some(target) = self.choice.take() else {
            return;
        };
        self.controller
            .update(cx, |controller, cx| controller.refund(target.node_id, cx));
        cx.notify();
    }

    pub(super) fn render_choice(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let target = self.choice.as_ref()?;
        let theme = Theme::get(cx);
        let close = cx.entity().downgrade();
        let mut modal = Modal::new("atlas-choice", format!("Choose {}", target.name))
            .w(px(460.))
            .on_close(move |_, cx| {
                let _ = close.update(cx, AtlasWorkspace::close_dialog);
            });
        for (index, option) in target.options.iter().enumerate() {
            let chosen = target.chosen == Some(option.effect_id);
            let effect_id = option.effect_id;
            let row = div()
                .id(ElementId::Name(format!("atlas-choice-{index}").into()))
                .debug_selector(move || format!("atlas-choice-{index}"))
                .flex()
                .flex_col()
                .gap(px(2.))
                .px(px(8.))
                .py(px(6.))
                .border_1()
                .border_color(if chosen {
                    colors::warn()
                } else {
                    colors::border()
                })
                .cursor_pointer()
                .hover(|style| style.bg(theme.controls.button.bg.hover))
                .on_click(cx.listener(move |this, _, _, cx| this.choose(Some(effect_id), cx)))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if chosen {
                            colors::warn()
                        } else {
                            theme.colors.text
                        })
                        .child(if chosen {
                            format!("✓ {}", option.name)
                        } else {
                            option.name.clone()
                        }),
                )
                .children(option.stats.iter().map(|line| {
                    div()
                        .text_size(theme.text.compact)
                        .text_color(theme.colors.text_muted)
                        .child(line.clone())
                }));
            modal = modal.child(row);
        }
        let can_clear = target.chosen.is_some();
        Some(
            modal
                .footer(
                    Button::new("atlas-choice-refund", "Refund")
                        .danger()
                        .on_click(cx.listener(|this, _, _, cx| this.refund_choice_node(cx))),
                )
                .footer(
                    Button::new("atlas-choice-clear", "Clear choice")
                        .disabled(!can_clear)
                        .on_click(cx.listener(|this, _, _, cx| this.choose(None, cx))),
                )
                .footer(
                    Button::new("atlas-choice-cancel", "Cancel")
                        .on_click(cx.listener(|this, _, _, cx| this.close_dialog(cx))),
                )
                .into_any_element(),
        )
    }
}
