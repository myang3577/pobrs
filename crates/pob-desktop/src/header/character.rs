//! The character popover of the header: the class, the level, the points, and the loadouts of the
//! build, and the commands for the whole build.

use gpui::{
    App, Context, Div, ElementId, IntoElement, Role, SharedString, Stateful, Window, div,
    prelude::*, px,
};
use pob_core::Game;
use pob_session::BuildView;
use rubigo::{Button, Checkbox, FocusableRow, Icon, IconName, TextTooltip, Theme};

use super::experience_multiplier::experience_multiplier_tooltip;
use super::point_summary::render_point_summary;
use super::{HeaderEvent, HeaderView};
use crate::widgets::form::muted;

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
    /// Closes the popover and asks the shell for `event`.
    fn leave_character(&mut self, event: HeaderEvent, cx: &mut Context<Self>) {
        self.close_popover(cx);
        cx.emit(event);
    }

    /// The content of the character popover.
    pub(super) fn render_character(
        &self,
        build: &BuildView,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(self.render_class_fields(build.game))
            .child(self.render_level(build, cx))
            .children(render_points(build, cx))
            .child(field(
                "Loadout",
                "header-loadouts",
                self.loadouts.select().clone(),
            ))
            .child(render_build_actions(build, cx))
            .child(self.render_other_builds(cx))
    }

    /// The builds that the user changed last, and the way to the library.
    fn render_other_builds(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let theme = Theme::get(cx);
        let rows = self.recent_builds.iter().enumerate().map(|(index, path)| {
            let target = path.clone();
            render_build_row(
                format!("header-recent-{index}"),
                path.clone(),
                IconName::Swords,
                theme,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.leave_character(HeaderEvent::OpenBuild(target.clone()), cx);
            }))
        });
        section(theme)
            .flex_col()
            .child(muted(
                if self.recent_builds.is_empty() {
                    "Other builds"
                } else {
                    "Recent builds"
                },
                cx,
            ))
            .children(rows)
            .child(
                render_build_row(
                    "header-all-builds".to_owned(),
                    "All builds and import".to_owned(),
                    IconName::FolderOpen,
                    theme,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.leave_character(HeaderEvent::OpenLibrary, cx);
                })),
            )
    }

    fn render_class_fields(&self, game: Game) -> impl IntoElement + use<> {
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

    fn render_level(&self, build: &BuildView, cx: &Context<Self>) -> impl IntoElement + use<> {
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

/// A part of the popover under a line.
fn section(theme: &Theme) -> Div {
    div()
        .flex()
        .pt(px(10.))
        .border_t_1()
        .border_color(theme.colors.hairline)
}

/// A row that opens `label`.
fn render_build_row(id: String, label: String, icon: IconName, theme: &Theme) -> Stateful<Div> {
    let selector = id.clone();
    div()
        .id(ElementId::from(SharedString::from(id)))
        .debug_selector(move || selector)
        .role(Role::Button)
        .aria_label(label.clone())
        .focusable_row(theme)
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(8.))
        .py(px(6.))
        .mx(px(-8.))
        .rounded(theme.border.radius)
        .cursor_pointer()
        .hover(|style| style.bg(theme.colors.raised))
        .child(Icon::new(icon).color(theme.colors.text_muted))
        .child(
            div()
                .min_w_0()
                .overflow_hidden()
                .text_ellipsis()
                .whitespace_nowrap()
                .child(label),
        )
}

fn render_points(build: &BuildView, cx: &Context<HeaderView>) -> Option<impl IntoElement + use<>> {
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
            .child(render_point_summary(build.game, counts, on_cycle, cx)),
    ))
}

fn render_build_actions(build: &BuildView, cx: &Context<HeaderView>) -> impl IntoElement + use<> {
    let theme = Theme::get(cx);
    section(theme)
        .flex_wrap()
        .gap(px(8.))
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
