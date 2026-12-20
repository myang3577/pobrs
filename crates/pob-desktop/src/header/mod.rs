//! Top application header bar matching upstream `Build.lua` with Hairline 4a styling.

mod class_selects;
pub mod experience_multiplier;
pub mod game_metadata;
pub mod loadouts;
pub mod point_summary;

use gpui::{
    App, Context, Entity, EventEmitter, FontWeight, IntoElement, Render, ScrollHandle,
    SharedString, Subscription, Window, div, prelude::*, px, white,
};
use pob_core::Game;
use pob_session::BuildView;
use rubigo::{
    Button, FocusableRow, NumberField, NumberFieldEvent, ScrollArea, ScrollAxes, Scrollbar, Select,
    SelectEntry, SelectEvent, TextTooltip, Theme,
};

use class_selects::ClassSelects;
pub use class_selects::{PendingClassChange, current_class_name, keeps_nodes};
use experience_multiplier::experience_multiplier_tooltip;
use game_metadata::{GAMES, display_build_name, game_label};
use loadouts::{LoadoutsAction, LoadoutsDropdown};
use point_summary::render_point_summary;

use crate::session::SessionController;
use crate::widgets::colors;

const MIN_LEVEL: f64 = 1.0;
const MAX_LEVEL: f64 = 100.0;

/// Events emitted by [`HeaderView`] to the root shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeaderEvent {
    /// User clicked the other game button.
    SwitchGame(Game),
    /// User clicked the `PoE` 2 point summary to cycle passive allocation mode.
    CycleAllocMode,
    /// User picked a class that disconnects allocated passive nodes.
    RequestClassChange(PendingClassChange),
    /// User clicked the missing game data badge.
    OpenImport,
    /// User clicked `Builds` in the header.
    OpenBuilds,
    /// User clicked `Save` in the header.
    Save,
    /// User clicked `Save As` in the header.
    OpenSaveAs,
    /// User selected `Manage` in the Loadouts dropdown.
    OpenManageLoadouts,
    /// User selected `Help >>` in the Loadouts dropdown.
    OpenLoadoutsHelp,
    /// User clicked `poe.ninja` in the header.
    OpenSimilarBuilds,
}

/// Top bar with game select, file/history actions, build name, point summary, level, and
/// class/ascendancy/bloodline/loadout selectors. Fits at 1280 px without scrolling; narrower
/// windows truncate the build name and scroll sideways as a fallback.
pub struct HeaderView {
    session: Entity<SessionController>,
    game_select: Entity<Select>,
    level_field: Entity<NumberField>,
    class_selects: ClassSelects,
    loadouts: LoadoutsDropdown,
    scroll: ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<HeaderEvent> for HeaderView {}

impl HeaderView {
    /// Creates the header view bound to `session`.
    pub fn new(
        session: Entity<SessionController>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let active_game = session.read(cx).active_game();
        let game_entries = GAMES
            .into_iter()
            .map(|game| SelectEntry::option(game_label(game)))
            .collect();
        let game_selected = GAMES.iter().position(|&game| game == active_game);
        let game_select = cx.new(|cx| {
            Select::new("header-game", game_entries, cx)
                .aria_label("Game")
                .compact()
                .selected(game_selected)
        });

        let initial_level = session
            .read(cx)
            .build()
            .map_or(1.0, |build| f64::from(build.level));
        let level_field = cx.new(|cx| {
            NumberField::new(Some(initial_level), window, cx)
                .integer()
                .range(MIN_LEVEL, MAX_LEVEL)
                .wheel_step()
                .aria_label("Level", cx)
                .compact(cx)
        });

        let class_selects = ClassSelects::new(
            cx,
            Self::on_class_selected,
            Self::on_ascendancy_selected,
            Self::on_bloodline_selected,
        );
        let loadouts = LoadoutsDropdown::new(
            session.clone(),
            |this: &mut Self| &mut this.loadouts,
            |_, action, cx| match action {
                LoadoutsAction::Manage => cx.emit(HeaderEvent::OpenManageLoadouts),
                LoadoutsAction::Help => cx.emit(HeaderEvent::OpenLoadoutsHelp),
            },
            cx,
        );

        let subscriptions = vec![
            cx.observe(&session, |this, _, cx| this.sync_controls(cx)),
            cx.subscribe(&game_select, |this, _, event, cx| {
                if let SelectEvent::Change(index) = *event {
                    this.on_game_selected(index, cx);
                }
            }),
            cx.subscribe(&level_field, |this, _, event, cx| {
                if let NumberFieldEvent::Commit(Some(value)) = *event {
                    #[expect(
                        clippy::cast_possible_truncation,
                        clippy::cast_sign_loss,
                        reason = "Level field is integer-rounded and clamped to 1..=100."
                    )]
                    let level = value.round().clamp(MIN_LEVEL, MAX_LEVEL) as u32;
                    this.commit_level(Some(level), cx);
                }
            }),
        ];

        let mut header = Self {
            session,
            game_select,
            level_field,
            class_selects,
            loadouts,
            scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        };
        header.sync_controls(cx);
        header
    }

    fn sync_controls(&mut self, cx: &mut Context<Self>) {
        self.sync_game_select(cx);
        let (build_snapshot, ascendancies) = {
            let session = self.session.read(cx);
            (session.build().cloned(), session.ascendancies().to_vec())
        };
        if let Some(build) = &build_snapshot {
            let level = Some(f64::from(build.level));
            if self.level_field.read(cx).value() != level {
                self.level_field
                    .update(cx, |field, cx| field.set_value(level, cx));
            }
            self.class_selects.sync(build, &ascendancies, cx);
            self.loadouts.sync(build, cx);
        }
        cx.notify();
    }

    fn sync_game_select(&self, cx: &mut Context<Self>) {
        let active = self.session.read(cx).active_game();
        let selected = GAMES.iter().position(|&game| game == active);
        self.game_select
            .update(cx, |select, cx| select.set_selected(selected, cx));
    }

    /// Header Loadouts dropdown controller.
    #[must_use]
    pub const fn loadouts(&self) -> &LoadoutsDropdown {
        &self.loadouts
    }

    /// Horizontal scroll handle of the header bar.
    #[must_use]
    pub const fn scroll_handle(&self) -> &ScrollHandle {
        &self.scroll
    }

    /// Game select control in the header.
    #[must_use]
    pub const fn game_select(&self) -> &Entity<Select> {
        &self.game_select
    }

    fn on_game_selected(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(&candidate) = GAMES.get(index) else {
            return;
        };
        if candidate == self.session.read(cx).active_game() {
            return;
        }
        // Keep the select on the active game until the switch completes (a guard may cancel it).
        self.sync_game_select(cx);
        cx.emit(HeaderEvent::SwitchGame(candidate));
    }

    fn commit_level(&self, level: Option<u32>, cx: &mut Context<Self>) {
        let Some(build) = self.session.read(cx).build().cloned() else {
            return;
        };
        let class_name = current_class_name(&build);
        let bandit = bandit_of(&build);
        self.session.update(cx, |session, cx| {
            session.set_build_header(level, class_name, build.ascend_class_name, bandit, cx);
        });
    }

    fn toggle_level_mode(&mut self, cx: &mut Context<Self>) {
        let Some(build) = self.session.read(cx).build().cloned() else {
            return;
        };
        let next_level = if build.level_auto {
            Some(build.level)
        } else {
            None
        };
        self.commit_level(next_level, cx);
    }

    fn on_class_selected(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(next_class) = self.class_selects.class_value(index) else {
            return;
        };
        self.request_class_change(next_class, None, cx);
    }

    fn on_ascendancy_selected(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(raw) = self.class_selects.ascendancy_value(index) else {
            return;
        };
        let next_ascendancy = (!raw.is_empty()).then(|| raw.to_owned());
        let Some(build) = self.session.read(cx).build().cloned() else {
            return;
        };
        let class_name = current_class_name(&build);
        self.request_class_change(class_name, next_ascendancy, cx);
    }

    fn on_bloodline_selected(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(id) = self.class_selects.bloodline_value(index) else {
            return;
        };
        self.session.update(cx, |session, cx| {
            session.set_secondary_ascendancy(id, cx);
        });
    }

    fn request_class_change(
        &mut self,
        class_name: String,
        ascendancy_name: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let Some(build) = self.session.read(cx).build().cloned() else {
            return;
        };
        if !keeps_nodes(&build, &class_name) {
            // Re-sync selects so the trigger reflects the active build until confirmed.
            self.sync_controls(cx);
            cx.emit(HeaderEvent::RequestClassChange(PendingClassChange {
                class_name,
                ascendancy_name,
                node_id: None,
            }));
            return;
        }
        self.session.update(cx, |session, cx| {
            session.change_class(class_name, ascendancy_name, false, None, cx);
        });
    }

    fn render_game_select(&self) -> impl IntoElement {
        div()
            .debug_selector(|| "header-game".to_owned())
            .flex_none()
            .w(px(60.))
            .child(self.game_select.clone())
    }

    fn render_actions(&self, build: Option<&BuildView>, cx: &Context<Self>) -> impl IntoElement {
        let can_undo = build.is_some_and(|b| b.session.can_undo);
        let can_redo = build.is_some_and(|b| b.session.can_redo);
        let is_named = build.is_some_and(|b| b.session.active_build_name.is_some());
        let save_disabled =
            build.is_none() || (is_named && build.is_some_and(|b| !b.session.is_dirty));
        let save_as_disabled = build.is_none() || !is_named;
        let undo_session = self.session.clone();
        let redo_session = self.session.clone();

        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(2.))
            .child(
                Button::new("header-builds", "Builds")
                    .compact()
                    .px(px(4.))
                    .tooltip("Builds home page")
                    .text_size(px(13.))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(HeaderEvent::OpenBuilds))),
            )
            .child(action_divider())
            .child(
                Button::new("header-save", "Save")
                    .compact()
                    .px(px(4.))
                    .tooltip("Save build (Ctrl/Cmd+S)")
                    .text_size(px(13.))
                    .disabled(save_disabled)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(HeaderEvent::Save))),
            )
            .child(action_divider())
            .child(
                Button::new("header-save-as", "Save As")
                    .compact()
                    .px(px(4.))
                    .text_size(px(13.))
                    .disabled(save_as_disabled)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(HeaderEvent::OpenSaveAs))),
            )
            .child(action_divider())
            .child(
                Button::new("header-undo", "Undo")
                    .compact()
                    .px(px(4.))
                    .tooltip("Undo (Ctrl/Cmd+Z)")
                    .text_size(px(13.))
                    .disabled(!can_undo)
                    .on_click(move |_, _, cx| {
                        undo_session.update(cx, SessionController::undo);
                    }),
            )
            .child(action_divider())
            .child(
                Button::new("header-redo", "Redo")
                    .compact()
                    .px(px(4.))
                    .tooltip("Redo (Ctrl/Cmd+Shift+Z)")
                    .text_size(px(13.))
                    .disabled(!can_redo)
                    .on_click(move |_, _, cx| {
                        redo_session.update(cx, SessionController::redo);
                    }),
            )
            .child(action_divider())
            .child(
                Button::new("header-poe-ninja", "poe.ninja")
                    .compact()
                    .px(px(4.))
                    .tooltip("Find similar builds on poe.ninja")
                    .text_size(px(13.))
                    .disabled(build.is_none())
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(HeaderEvent::OpenSimilarBuilds))),
            )
    }

    fn render_build_name(build: &BuildView, cx: &App) -> impl IntoElement {
        let theme = Theme::get(cx);
        let full_path = build
            .session
            .active_build_name
            .as_deref()
            .unwrap_or("Unnamed build");
        let short_name = display_build_name(full_path);
        let label = if build.session.is_dirty {
            format!("● {short_name}")
        } else {
            short_name.to_owned()
        };
        let tooltip_path: SharedString = full_path.to_owned().into();

        // Takes the remaining space on wide windows and shrinks first on narrow windows.
        div()
            .id("header-build-name")
            .debug_selector(|| "header-build-name".to_owned())
            .flex()
            .flex_1()
            .items_center()
            .gap(px(4.))
            .min_w(px(100.))
            .text_size(theme.text.compact)
            .tooltip(move |_, cx| {
                let text = tooltip_path.clone();
                cx.new(|_| TextTooltip(text)).into()
            })
            .child(
                div()
                    .flex_none()
                    .text_color(theme.colors.text_muted)
                    .whitespace_nowrap()
                    .child("Build:"),
            )
            .child(
                div()
                    .debug_selector(|| "header-build-name-text".to_owned())
                    .flex_1()
                    .min_w(px(56.))
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if build.session.is_dirty {
                        colors::warn()
                    } else {
                        white()
                    })
                    .child(label),
            )
    }

    fn render_level_control(&self, build: &BuildView, cx: &Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let mode_label = if build.level_auto { "Auto" } else { "Manual" };
        let xp_tooltip: SharedString = experience_multiplier_tooltip(build.level).into();

        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(4.))
            .text_size(theme.text.compact)
            .child(
                Button::new("header-level-mode", mode_label)
                    .aria_label("Auto level")
                    .pressed(build.level_auto)
                    .compact()
                    .px(px(4.))
                    .tooltip("In Auto, the level follows the allocated passive points.")
                    .text_size(theme.text.compact)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_level_mode(cx))),
            )
            .child(div().text_color(theme.colors.text_muted).child("Level"))
            .child(
                div()
                    .id("header-level-field")
                    .debug_selector(|| "header-level-field".to_owned())
                    .w(px(36.))
                    .tooltip(move |_, cx| {
                        let text = xp_tooltip.clone();
                        cx.new(|_| TextTooltip(text)).into()
                    })
                    .child(self.level_field.clone()),
            )
    }
}

impl Render for HeaderView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let (missing_data, build) = {
            let session = self.session.read(cx);
            let game = session.active_game();
            let missing_data = session.status().is_some() && !session.is_data_loaded(game);
            (missing_data, session.build().cloned())
        };

        let header_entity = cx.entity().downgrade();
        let on_cycle = move |_: &mut Window, cx: &mut App| {
            let _ = header_entity.update(cx, |_, cx| cx.emit(HeaderEvent::CycleAllocMode));
        };

        let bar = div()
            .scroll_area("header-scroll", ScrollAxes::Horizontal, &self.scroll)
            .debug_selector(|| "header-scroll".to_owned())
            .flex()
            .items_center()
            .gap(px(4.))
            .px(px(6.))
            .py(px(6.))
            .child(self.render_game_select())
            .child(self.render_actions(build.as_ref(), cx))
            .when_some(build.as_ref(), |bar, build| {
                bar.child(Self::render_build_name(build, cx)).child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(px(4.))
                        .child(render_point_summary(
                            build.game,
                            &build.allocation_counts,
                            Some(on_cycle),
                            cx,
                        ))
                        .child(self.render_level_control(build, cx))
                        .child(self.class_selects.render(build.game, window))
                        .child(self.loadouts.render()),
                )
            })
            .when(missing_data, |bar| {
                bar.child(
                    div().ml_auto().flex_none().child(
                        div()
                            .id("header-missing-data")
                            .px(px(8.))
                            .py(px(2.))
                            .border_1()
                            .border_color(colors::warn())
                            .text_color(colors::warn())
                            .text_size(theme.text.compact)
                            .focusable_row(theme)
                            .cursor_pointer()
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(HeaderEvent::OpenImport)))
                            .child("Game data: Not Loaded"),
                    ),
                )
            });

        div()
            .relative()
            .flex_none()
            .bg(theme.colors.surface)
            .border_b_1()
            .border_color(theme.colors.hairline)
            .font_family(theme.text.family.clone())
            .text_size(px(13.))
            .text_color(theme.colors.text)
            .child(bar)
            .child(
                Scrollbar::horizontal("header-scrollbar", &self.scroll)
                    .overlay()
                    .auto_hide(),
            )
    }
}

fn action_divider() -> impl IntoElement {
    div().w(px(1.)).h(px(16.)).bg(colors::action_divider())
}

fn bandit_of(build: &BuildView) -> Option<String> {
    match build.bandit.as_deref() {
        Some(bandit @ ("Alira" | "Kraityn" | "Oak")) => Some(bandit.to_owned()),
        _ => None,
    }
}
