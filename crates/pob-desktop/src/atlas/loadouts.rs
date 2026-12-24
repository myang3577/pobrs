//! The loadout buttons of the atlas tree header, their right-click menu, and the rename dialog.

use gpui::{
    AnyElement, AppContext, Context, Div, ElementId, Entity, Focusable, IntoElement, ParentElement,
    Styled, Subscription, Window, div, prelude::*, px,
};
use pob_build::atlas::{AtlasTree, MAX_LOADOUTS};
use pob_core::Game;
use rubigo::{Button, IconName, MenuItem, Modal, TextInput, TextInputEvent, Theme};

use super::workspace::AtlasWorkspace;
use crate::dialogs::form_helpers::labeled_field;
use crate::widgets::colors;
use crate::widgets::context_menu::{danger_entry, join_groups, object_menu, view_entry};

/// The open rename dialog of a loadout.
pub(crate) struct LoadoutRename {
    pub(crate) index: usize,
    pub(crate) input: Entity<TextInput>,
    _subscription: Subscription,
}

impl AtlasWorkspace {
    /// Opens the rename dialog of the loadout at `index`.
    pub fn start_rename_loadout(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(name) = self
            .controller
            .read(cx)
            .snapshot()
            .and_then(|snap| snap.tree.loadouts.get(index))
            .map(|loadout| loadout.name.clone())
        else {
            return;
        };
        let input = cx.new(|cx| {
            let mut input = TextInput::new(window, cx);
            input.set_text(name, cx);
            input.select_all_text(cx);
            input
        });
        let subscription = cx.subscribe(&input, |this, _, event, cx| match event {
            TextInputEvent::Submit => this.submit_rename_loadout(cx),
            TextInputEvent::Cancel => this.close_dialog(cx),
            TextInputEvent::Change => cx.notify(),
        });
        self.rename = Some(LoadoutRename {
            index,
            input,
            _subscription: subscription,
        });
        cx.notify();
    }

    /// The name in the open rename dialog.
    #[must_use]
    pub fn rename_text(&self, cx: &gpui::App) -> Option<String> {
        let rename = self.rename.as_ref()?;
        Some(rename.input.read(cx).text().to_string())
    }

    /// Sets the name in the open rename dialog.
    pub fn set_rename_text(&mut self, text: &str, cx: &mut Context<Self>) {
        if let Some(rename) = &self.rename {
            let text = text.to_owned();
            rename
                .input
                .update(cx, |input, cx| input.set_text(text, cx));
        }
    }

    /// Renames the loadout of the open rename dialog and closes it. An empty name keeps the
    /// dialog open.
    pub fn submit_rename_loadout(&mut self, cx: &mut Context<Self>) {
        let Some(rename) = &self.rename else {
            return;
        };
        let name = rename.input.read(cx).text().trim().to_owned();
        if name.is_empty() {
            return;
        }
        let index = rename.index;
        self.rename = None;
        self.controller.update(cx, |controller, cx| {
            controller.rename_loadout(index, &name, cx);
        });
        cx.notify();
    }

    /// The loadout buttons `1`–`3`, the active one pressed and filled in gold, and `+` while
    /// there are fewer than three.
    pub(super) fn render_loadout_buttons(tree: &AtlasTree, cx: &Context<Self>) -> Div {
        let background = Theme::get(cx).colors.background;
        let game = tree.game;
        let count = tree.loadouts.len();
        let view = cx.entity().downgrade();
        let buttons = tree.loadouts.iter().enumerate().map(|(index, loadout)| {
            let active = index == tree.active_loadout;
            let button = Button::new(
                ElementId::Name(format!("atlas-loadout-{index}").into()),
                (index + 1).to_string(),
            )
            .compact()
            .pressed(active)
            .when(active, |button| button.text_color(background))
            .tooltip(loadout.name.clone())
            .on_click(cx.listener(move |this, _, _, cx| {
                this.controller
                    .update(cx, |controller, cx| controller.switch_loadout(index, cx));
            }));
            let menu_view = view.clone();
            object_menu(
                ElementId::Name(format!("atlas-loadout-menu-{index}").into()),
                div()
                    .debug_selector(move || format!("atlas-loadout-{index}"))
                    .when(active, |el| el.bg(colors::warn()))
                    .child(button),
                move |_, _| loadout_menu(game, index, count, &menu_view),
            )
            .into_any_element()
        });
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(2.))
            .children(buttons)
            .when(count < MAX_LOADOUTS, |row| {
                row.child(
                    div()
                        .debug_selector(|| "atlas-loadout-add".to_owned())
                        .child(
                            Button::new("atlas-loadout-add", "+")
                                .compact()
                                .tooltip("New loadout")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.controller.update(cx, |controller, cx| {
                                        controller.add_loadout(cx);
                                    });
                                })),
                        ),
                )
            })
    }

    pub(super) fn render_rename(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let rename = self.rename.as_ref()?;
        let close = cx.entity().downgrade();
        let can_save = !rename.input.read(cx).text().trim().is_empty();
        Some(
            Modal::new("atlas-loadout-rename", "Rename loadout")
                .w(px(360.))
                .initial_focus(rename.input.focus_handle(cx))
                .on_close(move |_, cx| {
                    let _ = close.update(cx, AtlasWorkspace::close_dialog);
                })
                .child(labeled_field("Name:", rename.input.clone(), cx))
                .footer(
                    Button::new("atlas-loadout-rename-save", "Rename")
                        .primary()
                        .disabled(!can_save)
                        .on_click(cx.listener(|this, _, _, cx| this.submit_rename_loadout(cx))),
                )
                .footer(
                    Button::new("atlas-loadout-rename-cancel", "Cancel")
                        .on_click(cx.listener(|this, _, _, cx| this.close_dialog(cx))),
                )
                .into_any_element(),
        )
    }
}

/// The right-click menu of the loadout at `index`: Copy link (`PoE` 1) or Copy pobrs code
/// (`PoE` 2), Rename, and Delete unless it is the last.
pub(crate) fn loadout_menu(
    game: Game,
    index: usize,
    count: usize,
    view: &gpui::WeakEntity<AtlasWorkspace>,
) -> Vec<MenuItem> {
    let copy_label = match game {
        Game::Poe1 => "Copy link",
        Game::Poe2 => "Copy pobrs code",
    };
    let copy_link = view_entry(copy_label, IconName::Copy, view, move |this, _, cx| {
        this.copy_loadout_link(index, cx);
    });
    let rename = view_entry(
        "Rename…",
        IconName::Pencil,
        view,
        move |this, window, cx| {
            this.start_rename_loadout(index, window, cx);
        },
    );
    let delete = danger_entry("Delete", view, move |this, _, cx| {
        this.controller
            .update(cx, |controller, cx| controller.delete_loadout(index, cx));
    })
    .disabled(count <= 1);
    join_groups([vec![copy_link, rename], vec![delete]])
}
