//! Top application header bar matching upstream `Build.lua` with Hairline 4a styling.

mod agent_activity;
mod class_selects;
pub mod experience_multiplier;
pub mod game_metadata;
pub mod loadouts;
pub mod point_summary;

use gpui::{
    App, BoxShadow, Context, Entity, EventEmitter, FontWeight, IntoElement, Render, ScrollHandle,
    SharedString, Subscription, Window, div, prelude::*, px, white,
};
use pob_core::Game;
use pob_session::BuildView;
use rubigo::{
    Button, FocusableRow, NumberField, NumberFieldEvent, ScrollArea, ScrollAxes, Scrollbar, Theme,
};

use agent_activity::AgentSlot;
use class_selects::ClassSelects;
pub use class_selects::{PendingClassChange, current_class_name, keeps_nodes};
use experience_multiplier::experience_multiplier_tooltip;
use game_metadata::{GAMES, display_build_name, game_label};
use loadouts::{LoadoutsAction, LoadoutsDropdown};
use point_summary::render_point_summary;
use rubigo::TextTooltip;

use crate::session::SessionController;
use crate::widgets::colors;
use crate::widgets::toggle_button::ToggleButton;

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
}

/// Top bar with game switcher, file/history actions, the last agent change, build name, point
/// summary, level, and class/ascendancy/bloodline selectors. A window too narrow for the controls
/// scrolls the bar sideways.
pub struct HeaderView {
    session: Entity<SessionController>,
    level_field: Entity<NumberField>,
    class_selects: ClassSelects,
    loadouts: LoadoutsDropdown,
    agent_slot: AgentSlot,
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
        let initial_level = session
            .read(cx)
            .build()
            .map_or(1.0, |build| f64::from(build.level));
        let level_field = cx.new(|cx| {
            NumberField::new(Some(initial_level), window, cx)
                .integer()
                .range(MIN_LEVEL, MAX_LEVEL)
                .step_buttons()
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
            level_field,
            class_selects,
            loadouts,
            agent_slot: AgentSlot::default(),
            scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        };
        header.sync_controls(cx);
        header
    }

    fn sync_controls(&mut self, cx: &mut Context<Self>) {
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

    /// Header Loadouts dropdown controller.
    #[must_use]
    pub const fn loadouts(&self) -> &LoadoutsDropdown {
        &self.loadouts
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

    fn render_game_switcher(active_game: Game, cx: &Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        div()
            .flex()
            .flex_none()
            .items_center()
            .children(GAMES.into_iter().map(|candidate| {
                let selected = candidate == active_game;
                let mut button = div()
                    .id(SharedString::from(format!("game-{candidate}")))
                    .debug_selector(move || format!("game-{candidate}"))
                    .toggle_button(selected)
                    .aria_label(game_label(candidate))
                    .flex()
                    .items_center()
                    .justify_center()
                    .px(px(8.))
                    .py(px(3.))
                    .font_family(theme.text.family.clone())
                    .text_size(px(13.))
                    .focusable_row(theme)
                    .cursor_pointer()
                    .on_click(cx.listener(move |_, _, _, cx| {
                        if !selected {
                            cx.emit(HeaderEvent::SwitchGame(candidate));
                        }
                    }))
                    .child(game_label(candidate));

                if selected {
                    button = button
                        .text_color(white())
                        .font_weight(FontWeight::SEMIBOLD)
                        .shadow(vec![
                            BoxShadow::new(
                                px(0.),
                                -theme.border.selection_width,
                                theme.colors.accent_line,
                            )
                            .inset(),
                        ]);
                } else {
                    button = button.text_color(colors::game_inactive()).hover(|style| {
                        style.text_color(theme.controls.tab.text.hover).bg(theme
                            .controls
                            .button
                            .bg
                            .hover)
                    });
                }
                button
            }))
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
            .gap(px(4.))
            .child(
                Button::new("header-builds", "Builds")
                    .compact()
                    .tooltip("Saved builds")
                    .text_size(px(13.))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(HeaderEvent::OpenBuilds))),
            )
            .child(action_divider())
            .child(
                Button::new("header-save", "Save")
                    .compact()
                    .tooltip("Save build (Ctrl/Cmd+S)")
                    .text_size(px(13.))
                    .disabled(save_disabled)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(HeaderEvent::Save))),
            )
            .child(action_divider())
            .child(
                Button::new("header-save-as", "Save As")
                    .compact()
                    .text_size(px(13.))
                    .disabled(save_as_disabled)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(HeaderEvent::OpenSaveAs))),
            )
            .child(action_divider())
            .child(
                Button::new("header-undo", "Undo")
                    .compact()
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
                    .tooltip("Redo (Ctrl/Cmd+Shift+Z)")
                    .text_size(px(13.))
                    .disabled(!can_redo)
                    .on_click(move |_, _, cx| {
                        redo_session.update(cx, SessionController::redo);
                    }),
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

        // The only control that shrinks, after the agent label has hidden.
        div()
            .id("header-build-name")
            .debug_selector(|| "header-build-name".to_owned())
            .flex()
            .items_center()
            .gap(px(4.))
            .min_w(px(120.))
            .flex_shrink(1.0)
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
                    .child("Current build:"),
            )
            .child(
                div()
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
            .gap(px(5.))
            .text_size(theme.text.compact)
            .child(
                Button::new("header-level-mode", mode_label)
                    .aria_label("Auto level")
                    .pressed(build.level_auto)
                    .compact()
                    .tooltip("In Auto, the level follows the allocated passive points.")
                    .text_size(theme.text.compact)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_level_mode(cx))),
            )
            .child(div().text_color(theme.colors.text_muted).child("Level"))
            .child(
                div()
                    .id("header-level-field")
                    .debug_selector(|| "header-level-field".to_owned())
                    .w(px(92.))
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
        let (game, missing_data, build) = {
            let session = self.session.read(cx);
            let game = session.active_game();
            let missing_data = session.status().is_some() && !session.is_data_loaded(game);
            (game, missing_data, session.build().cloned())
        };

        let header_entity = cx.entity().downgrade();
        let on_cycle = move |_: &mut Window, cx: &mut App| {
            let _ = header_entity.update(cx, |_, cx| cx.emit(HeaderEvent::CycleAllocMode));
        };

        let agent_activity = agent_activity::render_agent_activity(
            &self.session,
            &self.agent_slot,
            cx.entity_id(),
            window,
            cx,
        );
        let bar = div()
            .scroll_area("header-scroll", ScrollAxes::Horizontal, &self.scroll)
            .debug_selector(|| "header-scroll".to_owned())
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(12.))
            .py(px(6.))
            .child(Self::render_game_switcher(game, cx))
            .child(self.render_actions(build.as_ref(), cx))
            .children(agent_activity)
            .when_some(build.as_ref(), |bar, build| {
                bar.child(Self::render_build_name(build, cx)).child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(px(6.))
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
