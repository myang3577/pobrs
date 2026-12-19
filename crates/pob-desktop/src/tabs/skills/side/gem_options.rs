//! Gem Options panel at the bottom of the Skills tab left column.

use gpui::{
    App, Context, Div, Entity, IntoElement, ParentElement, Render, SharedString, Styled,
    Subscription, Window, div, prelude::*, px,
};
use pob_core::Game;
use pob_core::build_xml::{GemOptions, MAX_DEFAULT_GEM_QUALITY};
use pob_session::views::skill_views::options::{
    SORT_FIELD_CHOICES, default_level_choices, support_type_choices,
};
use rubigo::{
    Checkbox, NumberField, NumberFieldEvent, Select, SelectEntry, SelectEvent, SelectOption, Theme,
};

use crate::session::SessionController;
use crate::widgets::colors;
use rubigo::TextTooltip;

const LABEL_COL_WIDTH_PX: f32 = 148.0;

/// Stateful `Gem Options` panel bound to [`SessionController`].
pub(crate) struct GemOptionsPanel {
    session: Entity<SessionController>,
    game: Game,
    options: GemOptions,
    sort_field_select: Entity<Select>,
    default_level_select: Entity<Select>,
    default_quality_field: Entity<NumberField>,
    support_types_select: Entity<Select>,
    _subscriptions: Vec<Subscription>,
}

impl GemOptionsPanel {
    /// Creates the Gem Options panel bound to `session`.
    pub(crate) fn new(
        session: Entity<SessionController>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let game = session.read(cx).active_game();
        let sort_entries: Vec<SelectEntry> = SORT_FIELD_CHOICES
            .iter()
            .map(|choice| SelectEntry::option(choice.label))
            .collect();
        let sort_field_select = cx.new(|cx| {
            Select::new("gem-options-sort-stat", sort_entries, cx)
                .aria_label("Sort stat")
                .compact()
        });
        let default_level_select = cx.new(|cx| {
            Select::new("gem-options-default-level", level_entries(game), cx)
                .aria_label("Default gem level:")
                .compact()
        });
        let default_quality_field = cx.new(|cx| {
            NumberField::new(Some(0.0), window, cx)
                .integer()
                .range(0.0, f64::from(MAX_DEFAULT_GEM_QUALITY))
                .compact(cx)
        });
        let support_types_select = cx.new(|cx| {
            Select::new("gem-options-support-types", support_entries(game), cx)
                .aria_label("Show support gems:")
                .compact()
        });

        let subscriptions = vec![
            cx.observe(&session, |this, _, cx| this.sync(cx)),
            cx.subscribe(&sort_field_select, |this, _, event: &SelectEvent, cx| {
                if let SelectEvent::Change(idx) = *event
                    && let Some(choice) = SORT_FIELD_CHOICES.get(idx)
                {
                    let mut next = this.options;
                    next.sort_gems_by_dps_field = choice.value;
                    this.commit_options(next, cx);
                }
            }),
            cx.subscribe(&default_level_select, |this, _, event: &SelectEvent, cx| {
                if let SelectEvent::Change(idx) = *event
                    && let Some(choice) = default_level_choices(this.game).get(idx)
                {
                    let mut next = this.options;
                    next.default_gem_level = choice.value;
                    this.commit_options(next, cx);
                }
            }),
            cx.subscribe(
                &default_quality_field,
                |this, _, event: &NumberFieldEvent, cx| {
                    let NumberFieldEvent::Commit(val) = *event;
                    #[expect(
                        clippy::cast_possible_truncation,
                        clippy::cast_sign_loss,
                        reason = "Clamped non-negative integer within 0..=MAX_DEFAULT_GEM_QUALITY."
                    )]
                    let clamped = val.filter(|v| v.is_finite()).map_or(0, |v| {
                        v.round().clamp(0.0, f64::from(MAX_DEFAULT_GEM_QUALITY)) as u32
                    });
                    if clamped != this.options.default_gem_quality {
                        let mut next = this.options;
                        next.default_gem_quality = clamped;
                        this.commit_options(next, cx);
                    }
                },
            ),
            cx.subscribe(&support_types_select, |this, _, event: &SelectEvent, cx| {
                if let SelectEvent::Change(idx) = *event
                    && let Some(choice) = support_type_choices(this.game).get(idx)
                {
                    let mut next = this.options;
                    next.show_support_gem_types = choice.value;
                    this.commit_options(next, cx);
                }
            }),
        ];

        let mut panel = Self {
            session,
            game,
            options: GemOptions::default(),
            sort_field_select,
            default_level_select,
            default_quality_field,
            support_types_select,
            _subscriptions: subscriptions,
        };
        panel.sync(cx);
        panel
    }

    fn sync(&mut self, cx: &mut Context<Self>) {
        let (game, options) = {
            let session = self.session.read(cx);
            (
                session.active_game(),
                session
                    .build()
                    .map_or_else(GemOptions::default, |b| b.gem_options),
            )
        };
        let game_changed = self.game != game;
        self.game = game;
        self.options = options;

        if game_changed {
            self.default_level_select
                .update(cx, |s, cx| s.set_entries(level_entries(game), cx));
            self.support_types_select
                .update(cx, |s, cx| s.set_entries(support_entries(game), cx));
        }

        let sort_idx = SORT_FIELD_CHOICES
            .iter()
            .position(|c| c.value == options.sort_gems_by_dps_field)
            .unwrap_or(1);
        self.sort_field_select
            .update(cx, |s, cx| s.set_selected(Some(sort_idx), cx));

        let level_idx = default_level_choices(game)
            .iter()
            .position(|c| c.value == options.default_gem_level)
            .unwrap_or(0);
        self.default_level_select
            .update(cx, |s, cx| s.set_selected(Some(level_idx), cx));

        let qual = Some(f64::from(options.default_gem_quality));
        if self.default_quality_field.read(cx).value() != qual {
            self.default_quality_field
                .update(cx, |f, cx| f.set_value(qual, cx));
        }

        let support_idx = support_type_choices(game)
            .iter()
            .position(|c| c.value == options.show_support_gem_types)
            .unwrap_or(0);
        self.support_types_select
            .update(cx, |s, cx| s.set_selected(Some(support_idx), cx));

        cx.notify();
    }

    fn commit_options(&self, next: GemOptions, cx: &mut Context<Self>) {
        self.session
            .update(cx, |session, cx| session.set_gem_options(next, cx));
    }

    fn current_level_description(&self) -> Option<&'static str> {
        default_level_choices(self.game)
            .iter()
            .find(|c| c.value == self.options.default_gem_level)
            .and_then(|c| c.description)
    }
}

impl Render for GemOptionsPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.session.read(cx).build().is_none() {
            return div().into_any_element();
        }
        let theme = Theme::get(cx);
        let level_tip = self.current_level_description();

        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .p(px(8.))
            .bg(theme.colors.background)
            .border_1()
            .border_color(colors::border())
            .child(
                div()
                    .text_size(theme.text.compact)
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child("Gem Options"),
            )
            .child(option_row(
                "Sort gems by DPS:",
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        Checkbox::new("gem-options-sort-by-dps", "", self.options.sort_gems_by_dps)
                            .on_change(cx.listener(|this, checked: &bool, _, cx| {
                                let mut next = this.options;
                                next.sort_gems_by_dps = *checked;
                                this.commit_options(next, cx);
                            })),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(self.sort_field_select.clone()),
                    ),
                cx,
            ))
            .child(option_row(
                "Default gem level:",
                div()
                    .id("gem-options-default-level-wrap")
                    .w_full()
                    .when_some(level_tip, |el, tip| {
                        el.tooltip(move |_, cx| {
                            cx.new(|_| TextTooltip(SharedString::from(tip))).into()
                        })
                    })
                    .child(self.default_level_select.clone()),
                cx,
            ))
            .child(option_row(
                "Default gem quality:",
                div()
                    .debug_selector(|| "skills-default-quality".to_owned())
                    .w(px(64.))
                    .child(self.default_quality_field.clone()),
                cx,
            ))
            .child(option_row(
                "Show support gems:",
                div().w_full().child(self.support_types_select.clone()),
                cx,
            ))
            .child(option_row(
                "Show legacy gems:",
                Checkbox::new("gem-options-show-legacy", "", self.options.show_legacy_gems)
                    .on_change(cx.listener(|this, checked: &bool, _, cx| {
                        let mut next = this.options;
                        next.show_legacy_gems = *checked;
                        this.commit_options(next, cx);
                    })),
                cx,
            ))
            .into_any_element()
    }
}

fn option_row(label: &'static str, control: impl IntoElement, cx: &App) -> Div {
    let theme = Theme::get(cx);
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .w(px(LABEL_COL_WIDTH_PX))
                .flex_none()
                .text_right()
                .text_size(theme.text.compact)
                .text_color(theme.colors.text_muted)
                .child(label),
        )
        .child(div().flex_1().min_w_0().child(control))
}

fn level_entries(game: Game) -> Vec<SelectEntry> {
    default_level_choices(game)
        .iter()
        .map(|choice| {
            let mut opt = SelectOption::new(choice.label);
            if let Some(desc) = choice.description {
                opt = opt.tooltip(desc);
            }
            SelectEntry::Option(opt)
        })
        .collect()
}

fn support_entries(game: Game) -> Vec<SelectEntry> {
    support_type_choices(game)
        .iter()
        .map(|choice| SelectEntry::option(choice.label))
        .collect()
}
