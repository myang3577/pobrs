//! The toolbar at the top of the atlas tree page: the loadouts, the points, the search, the
//! summary panel toggle, and the "..." menu of the other commands.

use gpui::{Context, Div, IntoElement, ParentElement, Styled, div, prelude::*, px};
use pob_build::atlas::{AtlasVariant, MAX_LOADOUTS};
use pob_core::Game;
use rubigo::{Button, IconName, Menu, MenuItem};

use super::ToggleAtlasPanel;
use super::controller::AtlasController;
use super::panel;
use super::workspace::AtlasWorkspace;
use crate::rail::ToolId;
use crate::tabs::tree::toolbar::panel::{Matches, toolbar_bar, toolbar_end};
use crate::tabs::tree::toolbar::points::point_count;
use crate::widgets::context_menu::{danger_entry, join_groups, mod_key, view_entry};

impl AtlasWorkspace {
    /// The toolbar at the top of the atlas tree page.
    pub(super) fn render_toolbar(&self, cx: &Context<Self>) -> Option<Div> {
        let snapshot = self.controller.read(cx).snapshot()?;
        let has_multiple_loadouts = snapshot.tree.loadouts.len() > 1;
        let matches = Matches {
            ids: &self.search.matches,
            current: self.search.current,
        };
        let open = panel::is_open(cx);
        let panel_button = Button::new("atlas-panel-toggle", "Summary")
            .icon(ToolId::Atlas.icon())
            .flex_none()
            .pressed(open)
            .tooltip(if open {
                "Hide the atlas summary panel"
            } else {
                "Show the atlas summary panel"
            })
            .on_click(|_, window, cx| window.dispatch_action(Box::new(ToggleAtlasPanel), cx));
        Some(
            toolbar_bar("atlas-toolbar", cx)
                .when(has_multiple_loadouts, |bar| {
                    bar.child(
                        div()
                            .debug_selector(|| "atlas-loadout-select".to_owned())
                            .flex_none()
                            .child(self.loadout_select.clone()),
                    )
                })
                .child(
                    point_count(snapshot.points.used, snapshot.points.budget, "points", cx)
                        .debug_selector(|| "atlas-points".to_owned())
                        .px(px(4.)),
                )
                .child(toolbar_end(
                    &self.search_input,
                    &matches,
                    Self::step_search,
                    panel_button,
                    "atlas-more",
                    Self::render_more_menu(cx),
                    cx,
                )),
        )
    }

    /// The "..." menu of the toolbar.
    fn render_more_menu(cx: &Context<Self>) -> impl IntoElement + use<> {
        let view = cx.entity().downgrade();
        Menu::new(
            "atlas-more",
            "More tools for the atlas tree",
            move |_, cx| {
                view.update(cx, |this, cx| this.more_menu_items(cx))
                    .unwrap_or_default()
            },
        )
        .icon_only(IconName::Ellipsis)
    }

    /// The entries of the "..." menu of the atlas toolbar.
    #[must_use]
    pub(crate) fn more_menu_items(&self, cx: &Context<Self>) -> Vec<MenuItem> {
        let Some(snapshot) = self.controller.read(cx).snapshot() else {
            return Vec::new();
        };
        let view = cx.entity().downgrade();
        let game = snapshot.tree.game;
        let count = snapshot.tree.loadouts.len();
        let is_ruthless = snapshot.tree.variant == AtlasVariant::Ruthless;

        let new_loadout = view_entry(
            "New loadout",
            IconName::Plus,
            &view,
            |this: &mut Self, _, cx| {
                this.controller.update(cx, AtlasController::add_loadout);
            },
        )
        .disabled(count >= MAX_LOADOUTS);
        let copy_label = match game {
            Game::Poe1 => "Copy link",
            Game::Poe2 => "Copy pobrs code",
        };
        let copy_loadout = view_entry(copy_label, IconName::Copy, &view, |this, _, cx| {
            this.copy_active_link(cx);
        })
        .shortcut(mod_key("C"));
        let rename_loadout = view_entry(
            "Rename loadout…",
            IconName::Pencil,
            &view,
            |this: &mut Self, window, cx| {
                if let Some(active) = this.active_loadout(cx) {
                    this.start_rename_loadout(active, window, cx);
                }
            },
        );

        let ruthless = (game == Game::Poe1).then(|| {
            let next = if is_ruthless {
                AtlasVariant::Standard
            } else {
                AtlasVariant::Ruthless
            };
            view_entry(
                "Ruthless tree",
                IconName::Skull,
                &view,
                move |this, _, cx| {
                    this.controller
                        .update(cx, |controller, cx| controller.set_variant(next, cx));
                },
            )
            .checked(is_ruthless)
        });
        let zoom_in = view_entry("Zoom in", IconName::Plus, &view, |this, _, cx| {
            this.zoom(true, cx);
        })
        .shortcut("+");
        let zoom_out = view_entry("Zoom out", IconName::Minus, &view, |this, _, cx| {
            this.zoom(false, cx);
        })
        .shortcut("-");
        let show_all = view_entry(
            "Show the whole tree",
            IconName::Maximize2,
            &view,
            |this, _, cx| {
                this.fit_all(cx);
            },
        )
        .shortcut("0");

        let reset = view_entry(
            "Reset this loadout",
            IconName::RotateCcw,
            &view,
            |this, _, cx| {
                this.controller.update(cx, AtlasController::reset_loadout);
            },
        )
        .danger();
        let delete = danger_entry("Delete loadout", &view, |this, _, cx| {
            // An undo can switch the loadout while the menu is open.
            if let Some(active) = this.active_loadout(cx) {
                this.controller
                    .update(cx, |controller, cx| controller.delete_loadout(active, cx));
            }
        })
        .disabled(count <= 1);

        join_groups([
            vec![new_loadout, copy_loadout, rename_loadout],
            ruthless
                .into_iter()
                .chain([zoom_in, zoom_out, show_all])
                .collect(),
            vec![reset, delete],
        ])
    }
}
