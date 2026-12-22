//! The custom modifier section of the display item: "Add modifier...", "Add Crucible mod..."
//! right of it, the crafted, Crucible, and custom modifiers with Remove (upstream
//! `ItemsTabClass:UpdateCustomControls`), and the notable positions of a cluster jewel.

use gpui::{
    App, Context, Div, InteractiveElement, ParentElement, SharedString, StatefulInteractiveElement,
    Styled, Task, div, px,
};
use pob_build::{ClusterNotablePlace, ClusterNotablePosition, ItemCraftPatch};
use pob_core::Game;
use pob_session::views::DisplayItemView;
use pob_session::views::items::crafting::properties::{
    lists_modifiers, modifier_rows, takes_modifiers,
};
use rubigo::Theme;

use super::layout::{button, craft_row, subsection};
use super::{ItemControls, ItemControlsEvent};
use crate::widgets::colors;
use crate::widgets::keywords::KeywordText;

/// The most height of the modifier list before it scrolls.
const LIST_MAX_HEIGHT: f32 = 180.;

/// The Crucible nodes of the item: whether it has any, at a build revision.
#[derive(Default)]
pub(super) struct CustomControls {
    crucible: Option<(u64, bool)>,
    load: Option<(u64, Task<()>)>,
}

impl CustomControls {
    /// Finds out once per build revision whether the `PoE` 1 item has Crucible nodes.
    pub(super) fn sync(controls: &mut ItemControls, cx: &mut Context<ItemControls>) {
        if controls.game != Game::Poe1 || !controls.loaded(cx) {
            return;
        }
        let revision = controls.session.read(cx).build_revision();
        let this = &controls.custom;
        if this.crucible.is_some_and(|(at, _)| at == revision)
            || this.load.as_ref().is_some_and(|(at, _)| *at == revision)
        {
            return;
        }
        let item_id = controls.item_id;
        let task = controls
            .session
            .read(cx)
            .query(move |session| session.crucible_nodes(item_id), cx);
        let task = cx.spawn(async move |controls, cx| {
            let has_nodes = task.await.is_ok_and(|nodes| !nodes.is_empty());
            let _ = controls.update(cx, |controls, cx| {
                controls.custom.load = None;
                controls.custom.crucible = Some((revision, has_nodes));
                cx.notify();
            });
        });
        controls.custom.load = Some((revision, task));
    }

    /// The section: its buttons and the modifier list.
    pub(super) fn render(
        &self,
        game: Game,
        item: &DisplayItemView,
        busy: bool,
        loaded: bool,
        cx: &mut Context<ItemControls>,
    ) -> Div {
        let state = &item.craft_state;
        let mut buttons = craft_row();
        if takes_modifiers(state) {
            let crafted = !state.affix_slots.is_empty();
            buttons = buttons.child(button(
                "add-modifier",
                "Add modifier...",
                busy || !loaded,
                cx.listener(move |_, _, _, cx| {
                    cx.emit(ItemControlsEvent::AddModifier { crafted });
                }),
            ));
        }
        let crucible = self.crucible.is_some_and(|(_, has_nodes)| has_nodes);
        if loaded && game == Game::Poe1 && crucible {
            buttons = buttons.child(button(
                "add-crucible",
                "Add Crucible mod...",
                busy,
                cx.listener(|_, _, _, cx| cx.emit(ItemControlsEvent::Crucible)),
            ));
        }
        let mut section = subsection().child(buttons);
        let rows = modifier_rows(&state.mods);
        if lists_modifiers(state) && !rows.is_empty() {
            let muted = Theme::get(cx).colors.text_muted;
            let list = div()
                .id("custom-modifiers")
                .flex()
                .flex_col()
                .gap(px(3.))
                .max_h(px(LIST_MAX_HEIGHT))
                .overflow_y_scroll()
                .children(rows.into_iter().map(|row| {
                    let index = row.index;
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(button(
                            format!("remove-modifier-{index}"),
                            "Remove",
                            busy,
                            cx.listener(move |c, _, _, cx| {
                                c.patch(
                                    ItemCraftPatch {
                                        remove_mod_index: Some(index),
                                        ..ItemCraftPatch::default()
                                    },
                                    cx,
                                );
                            }),
                        ))
                        .child(div().flex_none().text_color(muted).child(row.label))
                        .child(
                            div()
                                .flex_1()
                                .child(KeywordText::new(("custom-mod", index), row.text)),
                        )
                }));
            section = section.child(list);
        }
        section
    }
}

/// "Notable positions (relative to entrance):" of a cluster jewel, or nothing without positions.
pub(super) fn render_positions(positions: &[ClusterNotablePosition], cx: &App) -> Option<Div> {
    if positions.is_empty() {
        return None;
    }
    let text = Theme::get(cx).colors.text;
    Some(
        subsection()
            .child("Notable positions (relative to entrance):")
            .child(
                div()
                    .flex()
                    .flex_col()
                    .children(positions.iter().map(|notable| {
                        let (place, color) = match notable.place {
                            ClusterNotablePlace::Front => ("Front", colors::ok()),
                            ClusterNotablePlace::Back => ("Back", text),
                            ClusterNotablePlace::End => ("End", text),
                        };
                        div()
                            .id(SharedString::from(format!(
                                "cluster-position-{}",
                                notable.name
                            )))
                            .flex()
                            .gap(px(4.))
                            .child(div().text_color(color).child(format!("{place}:")))
                            .child(notable.name.clone())
                    })),
            ),
    )
}
