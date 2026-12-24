//! The panel "Compare with": the pinned build, then the builds that the user added, each with its
//! portrait, and the commands that choose one.

use gpui::{
    AnyElement, App, ClickEvent, Context, FontWeight, IntoElement, SharedString, Window, actions,
    div, prelude::*, px,
};
use pob_build::ComparedBuildRow;
use rubigo::{Button, FocusableRow, Icon, IconName, Panel, Theme};

use super::CompareTab;
use crate::header::game_metadata::game_label;
use crate::header::{Portrait, render_portrait};
use crate::widgets::form::muted;
use crate::widgets::form::toggle_button::ToggleButton;
use crate::widgets::stat_deltas::gold;

/// Size of a portrait, and of the box of the pin.
const PORTRAIT_PX: f32 = 36.;
/// Lowest and greatest width of a row where the rows stand side by side.
const ROW_MIN_WIDTH: f32 = 200.;
const ROW_MAX_WIDTH: f32 = 320.;

actions!(
    compare,
    [
        /// Add a build to compare with: a code, a link, a file, or a saved build.
        AddComparedBuild,
        /// Compare your build with the pinned build: this build before your changes.
        CompareWithPinnedBuild,
    ]
);

/// `PoE 1, level 98, Deadeye`: the game, the level, and the ascendancy, else the class.
fn detail(row: &ComparedBuildRow) -> String {
    let summary = &row.summary;
    let game = game_label(summary.game);
    let level = summary.level;
    let class = summary
        .ascend_class_name
        .as_deref()
        .filter(|name| *name != "None")
        .or(summary.class_name.as_deref());
    match class {
        Some(class) => format!("{game}, level {level}, {class}"),
        None => format!("{game}, level {level}"),
    }
}

/// What a row of the list shows.
struct BuildRow {
    selector: String,
    art: AnyElement,
    name: SharedString,
    detail: SharedString,
    chosen: bool,
    remove: Option<Button>,
}

impl BuildRow {
    fn render(
        self,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        theme: &Theme,
    ) -> impl IntoElement {
        let selector = self.selector.clone();
        let border = if self.chosen {
            theme.colors.accent
        } else {
            theme.colors.hairline
        };
        let button = div()
            .id(SharedString::from(self.selector))
            .debug_selector(move || selector.clone())
            .toggle_button(self.chosen)
            .aria_label(self.name.clone())
            .focusable_row(theme)
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(px(10.))
            .p(px(7.))
            .rounded(theme.border.radius)
            .cursor_pointer()
            .on_click(on_click)
            .child(self.art)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.name),
                    )
                    .child(
                        div()
                            .text_size(theme.text.compact)
                            .text_color(theme.colors.text_muted)
                            .child(self.detail),
                    ),
            );
        div()
            .flex()
            .flex_1()
            .flex_basis(px(ROW_MIN_WIDTH))
            .min_w_0()
            .max_w(px(ROW_MAX_WIDTH))
            .items_center()
            .rounded(theme.border.radius)
            .border(theme.border.width)
            .border_color(border)
            .when(self.chosen, |row| row.bg(theme.colors.raised))
            .when(!self.chosen, |row| {
                row.hover(|style| style.bg(theme.colors.raised))
            })
            .child(button)
            .children(self.remove)
    }
}

impl CompareTab {
    /// Opens the dialog that adds a build.
    pub(crate) fn add_build(
        &mut self,
        _: &AddComparedBuild,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_import(window, cx);
    }

    /// Shows the pinned build beside the active build.
    pub(crate) fn compare_with_pin(
        &mut self,
        _: &CompareWithPinnedBuild,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.model
            .update(cx, super::model::ComparedBuilds::select_pin);
    }

    fn render_pinned_row(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let theme = Theme::get(cx);
        let model = self.model.read(cx);
        model.pin(cx)?;
        let art = div()
            .size(px(PORTRAIT_PX))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .child(Icon::new(IconName::Pin).size(px(20.)).color(gold()));
        let row = BuildRow {
            selector: "compare-build-pinned".to_owned(),
            art: art.into_any_element(),
            name: "Pinned build".into(),
            detail: "This build before your changes".into(),
            chosen: model.shows_pin(),
            remove: None,
        };
        let on_click = cx.listener(|tab, _: &ClickEvent, _, cx| {
            tab.model
                .update(cx, super::model::ComparedBuilds::select_pin);
        });
        Some(row.render(on_click, theme).into_any_element())
    }

    fn render_build_row(
        &self,
        index: usize,
        build: &ComparedBuildRow,
        cx: &Context<Self>,
    ) -> AnyElement {
        let theme = Theme::get(cx);
        let summary = &build.summary;
        let session = self.session.read(cx).build_session();
        let manifest = session.assets().game_asset_manifest(summary.game);
        let names = [
            summary.ascend_class_name.as_deref(),
            summary.class_name.as_deref(),
        ];
        let portrait = manifest
            .ok()
            .flatten()
            .and_then(|manifest| Portrait::of(names.into_iter().flatten(), &manifest));
        let remove = Button::new(format!("compare-remove-{index}"), "Remove from the list")
            .icon_only(IconName::X)
            .compact()
            .tooltip("Remove from the list")
            .on_click(cx.listener(move |tab, _, _, cx| {
                tab.model.update(cx, |model, cx| model.remove(index, cx));
            }));
        let row = BuildRow {
            selector: format!("compare-build-{index}"),
            art: render_portrait(portrait.as_ref(), PORTRAIT_PX, theme).into_any_element(),
            name: build.label.clone().into(),
            detail: detail(build).into(),
            chosen: self.model.read(cx).active() == Some(index),
            remove: Some(remove),
        };
        let on_click = cx.listener(move |tab, _: &ClickEvent, _, cx| {
            tab.model.update(cx, |model, cx| model.select(index, cx));
        });
        row.render(on_click, theme).into_any_element()
    }

    /// The panel "Compare with".
    pub(super) fn render_builds(&self, cx: &Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let model = self.model.read(cx);
        let has_build = self.session.read(cx).build().is_some();
        let rows = model
            .rows()
            .iter()
            .enumerate()
            .filter(|(_, row)| !row.is_pinned)
            .map(|(index, row)| self.render_build_row(index, row, cx));
        div().debug_selector(|| "compare-builds".to_owned()).child(
            Panel::new("Compare with")
                .icon(IconName::GitCompare, theme.colors.text_muted)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_start()
                        .gap(px(10.))
                        .when(!has_build, |list| {
                            list.child(muted("Open a build first.", cx))
                        })
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .flex_wrap()
                                .gap(px(6.))
                                .children(self.render_pinned_row(cx).filter(|_| has_build))
                                .children(rows),
                        )
                        .child(
                            Button::new("compare-import", "Add a build")
                                .icon(IconName::Plus)
                                .compact()
                                .disabled(!has_build)
                                .on_click(cx.listener(|tab, _, window, cx| {
                                    tab.open_import(window, cx);
                                })),
                        ),
                ),
        )
    }
}
