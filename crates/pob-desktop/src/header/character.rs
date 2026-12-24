//! The character popover of the header: the class, the level, the points, and the loadouts of the
//! build, and the commands for the whole build.

use gpui::{
    AnyElement, App, Context, FontWeight, IntoElement, MouseButton, SharedString, Window, anchored,
    deferred, div, point, prelude::*, px,
};
use pob_core::Game;
use pob_session::BuildView;
use rubigo::{
    Button, Checkbox, IconName, ScrollArea, ScrollAxes, Scrollbar, TextTooltip, Theme, layers,
};

use super::experience_multiplier::experience_multiplier_tooltip;
use super::point_summary::render_point_summary;
use super::{HeaderEvent, HeaderView};

/// The space for the header over the popover and for a gap under it.
const HEIGHT_MARGIN_PX: f32 = 120.;
const POPOVER_WIDTH_PX: f32 = 360.;
const LABEL_WIDTH_PX: f32 = 96.;

/// A row of the popover: `label` before `control`, which takes the rest of the width.
fn field(
    label: &'static str,
    selector: &'static str,
    control: impl IntoElement,
) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(div().flex_none().w(px(LABEL_WIDTH_PX)).child(label))
        .child(
            div()
                .debug_selector(move || selector.to_owned())
                .flex_1()
                .min_w_0()
                .child(control),
        )
}

impl HeaderView {
    /// Whether the character popover is open.
    #[must_use]
    pub const fn is_character_open(&self) -> bool {
        self.character_open
    }

    /// Opens or closes the character popover. The open popover has the focus, so Tab goes to its
    /// first control.
    pub fn toggle_character(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.dismiss_character(window, cx) {
            return;
        }
        self.character_open = true;
        self.previous_focus = window.focused(cx);
        window.focus(&self.character_focus, cx);
        cx.notify();
    }

    /// Closes the character popover and returns the focus to where it was. Returns whether the
    /// popover was open.
    pub fn dismiss_character(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let had_focus = self.character_focus.contains_focused(window, cx);
        let previous = self.previous_focus.take();
        let was_open = self.close_character(cx);
        if had_focus && let Some(previous) = previous.filter(|focus| focus.is_rendered(window)) {
            window.focus(&previous, cx);
        }
        was_open
    }

    /// Closes the character popover, for a dialog or a page that takes the focus. Returns whether
    /// it was open.
    pub(crate) fn close_character(&mut self, cx: &mut Context<Self>) -> bool {
        let was_open = std::mem::take(&mut self.character_open);
        if was_open {
            cx.notify();
        }
        was_open
    }

    /// Closes the popover and asks the shell for `event`.
    fn leave_character(&mut self, event: HeaderEvent, cx: &mut Context<Self>) {
        self.close_character(cx);
        cx.emit(event);
    }

    /// The popover, for a place under the character button. A layer under the popover takes the
    /// clicks outside it, and the lists of its selects draw over both.
    pub(super) fn render_character(
        &self,
        build: &BuildView,
        window: &Window,
        cx: &Context<Self>,
    ) -> AnyElement {
        let theme = Theme::get(cx);
        let view = window.viewport_size();
        let panel = div()
            .id("header-character")
            .debug_selector(|| "header-character".to_owned())
            .track_focus(&self.character_focus)
            .w(px(POPOVER_WIDTH_PX))
            .max_h((view.height - px(HEIGHT_MARGIN_PX)).max(px(200.)))
            .occlude()
            .flex()
            .rounded(theme.border.panel_radius)
            .bg(theme.colors.surface)
            .border_1()
            .border_color(theme.colors.border_strong)
            .shadow_lg()
            .text_color(theme.colors.text)
            .font_family(theme.text.family.clone())
            .text_size(theme.text.size)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .scroll_area(
                        "header-character-scroll",
                        ScrollAxes::Vertical,
                        &self.character_scroll,
                    )
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .p(px(16.))
                    .child(
                        div()
                            .font_family(theme.text.heading_family.clone())
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(theme.text.heading)
                            .child("Character"),
                    )
                    .child(self.render_class_fields(build.game))
                    .child(self.render_level(build, cx))
                    .children(render_points(build, cx))
                    .child(field(
                        "Loadout",
                        "header-loadouts",
                        self.loadouts.select().clone(),
                    ))
                    .child(render_build_actions(build, cx)),
            )
            .child(Scrollbar::vertical(
                "header-character-scrollbar",
                &self.character_scroll,
            ));
        let backdrop = div()
            .id("header-character-backdrop")
            .w(view.width)
            .h(view.height)
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.dismiss_character(window, cx);
                }),
            );
        div()
            .absolute()
            .left_0()
            .bottom(px(-4.))
            .child(
                deferred(anchored().position(point(px(0.), px(0.))).child(backdrop))
                    .with_priority(layers::POPOVER),
            )
            .child(deferred(anchored().child(panel)).with_priority(layers::POPOVER))
            .into_any_element()
    }

    fn render_class_fields(&self, game: Game) -> impl IntoElement {
        let selects = &self.class_selects;
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(field("Class", "header-class", selects.class().clone()))
            .child(field(
                "Ascendancy",
                "header-ascendancy",
                selects.ascendancy().clone(),
            ))
            .when(game == Game::Poe1, |fields| {
                fields.child(field(
                    "Bloodline",
                    "header-bloodline",
                    selects.bloodline().clone(),
                ))
            })
    }

    fn render_level(&self, build: &BuildView, cx: &Context<Self>) -> impl IntoElement {
        let experience: SharedString = experience_multiplier_tooltip(build.level).into();
        field(
            "Level",
            "header-level",
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .child(
                    div()
                        .id("header-level-field")
                        .debug_selector(|| "header-level-field".to_owned())
                        .w(px(64.))
                        .tooltip(move |_, cx| {
                            let text = experience.clone();
                            cx.new(|_| TextTooltip(text)).into()
                        })
                        .child(self.level_field.clone()),
                )
                .child(
                    Checkbox::new("header-level-mode", "Follow the points", build.level_auto)
                        .on_change(cx.listener(|this, _, _, cx| this.toggle_level_mode(cx))),
                ),
        )
    }
}

fn render_points(build: &BuildView, cx: &Context<HeaderView>) -> Option<impl IntoElement> {
    let counts = build.allocation_counts.as_ref()?;
    let header = cx.entity().downgrade();
    let on_cycle = move |_: &mut Window, cx: &mut App| {
        let _ = header.update(cx, |_, cx| cx.emit(HeaderEvent::CycleAllocMode));
    };
    Some(field(
        "Points",
        "header-points",
        div()
            .flex()
            .child(render_point_summary(build.game, counts, Some(on_cycle), cx)),
    ))
}

fn render_build_actions(build: &BuildView, cx: &Context<HeaderView>) -> impl IntoElement {
    let theme = Theme::get(cx);
    div()
        .flex()
        .flex_wrap()
        .gap(px(8.))
        .pt(px(10.))
        .border_t_1()
        .border_color(theme.colors.hairline)
        .child(
            Button::new("header-save-as", "Save as\u{2026}")
                .icon(IconName::Save)
                .disabled(build.session.active_build_name.is_none())
                .on_click(cx.listener(|this, _, _, cx| {
                    this.leave_character(HeaderEvent::OpenSaveAs, cx);
                })),
        )
        .child(
            Button::new("header-poe-ninja", "Similar builds")
                .icon(IconName::Search)
                .tooltip("Find similar builds on poe.ninja")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.leave_character(HeaderEvent::OpenSimilarBuilds, cx);
                })),
        )
}
