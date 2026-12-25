//! The field of the import panel, the build that it read, and what to do with it.

use gpui::{
    AnyElement, Context, Div, FontWeight, IntoElement, Render, Window, div, prelude::*, px,
};
use pob_build::BuildPreview;
use rubigo::{Button, Checkbox, Chip, IconName, Theme};

use super::mode::{ImportMode, part_label};
use super::{ImportPanel, ImportPanelEvent, Source};
use crate::header::game_metadata::game_label;
use crate::header::render_portrait;
use crate::widgets::colors;
use crate::widgets::context_menu::mod_key;
use crate::widgets::document_list::rules::name_of;
use crate::widgets::form::view_switch::view_switch;
use crate::widgets::form::{actions_row, muted};

const PORTRAIT_SIZE: f32 = 54.;
const NOT_A_BUILD: &str =
    "This isn\u{2019}t a build code, a link from a build site, or a build file.";

/// The name of the build: its own, or else its ascendancy or class.
fn title(build: &BuildPreview) -> &str {
    let names = [&build.name, &build.ascend_class_name, &build.class_name];
    names
        .into_iter()
        .flatten()
        .next()
        .map_or("Build", |name| name)
}

/// The game, the level, and the number of items, for example `PoE 2, level 92, 14 items`.
fn detail(build: &BuildPreview) -> String {
    let level = build.level.map(|level| format!("level {level}"));
    let items = match build.item_count {
        0 => None,
        1 => Some("1 item".to_owned()),
        count => Some(format!("{count} items")),
    };
    std::iter::once(game_label(build.game).to_owned())
        .chain(level)
        .chain(items)
        .collect::<Vec<_>>()
        .join(", ")
}

impl ImportPanel {
    /// What the panel does with the text, or why it cannot read it.
    fn render_state(&self, cx: &Context<Self>) -> AnyElement {
        let code = self.code_box.read(cx);
        let error = self
            .error()
            .or_else(|| code.download_error())
            .or_else(|| {
                let is_invalid = code.state().is_some_and(|state| !state.valid);
                is_invalid.then_some(NOT_A_BUILD)
            })
            .map(str::to_owned);
        let state = div().id("import-state").flex_1().min_w(px(200.));
        match error {
            Some(error) => state.text_color(colors::danger()).child(error),
            None if code.fetching() => state.child(muted("Downloading the build\u{2026}", cx)),
            None => state.child(muted("Reading the build\u{2026}", cx)),
        }
        .into_any_element()
    }

    fn render_build(source: &Source, cx: &Context<Self>) -> AnyElement {
        let theme = Theme::get(cx);
        div()
            .debug_selector(|| "import-build".to_owned())
            .flex()
            .flex_1()
            .min_w(px(200.))
            .items_center()
            .gap(px(14.))
            .child(render_portrait(
                source.portrait.as_ref(),
                PORTRAIT_SIZE,
                theme,
            ))
            .child(
                div()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::BOLD)
                            .child(title(&source.preview).to_owned()),
                    )
                    .child(muted(detail(&source.preview), cx)),
            )
            .into_any_element()
    }

    /// What an import can do with the build, or where a build of the other game opens.
    fn render_modes(&self, source: &Source, cx: &Context<Self>) -> AnyElement {
        if !self.has_modes(cx) {
            let game = game_label(source.preview.game);
            return Chip::new(format!("Opens in {game}"))
                .icon(IconName::ArrowRight)
                .into_any_element();
        }
        let chosen = self.mode(cx);
        let modes = ImportMode::ALL.map(|mode| {
            let button = Button::new(("import-mode", mode as usize), mode.label())
                .tooltip(mode.tooltip())
                .on_click(cx.listener(move |this, _, _, cx| this.choose_mode(mode, cx)));
            (button, mode == chosen)
        });
        view_switch(modes, cx)
            .debug_selector(|| "import-modes".to_owned())
            .into_any_element()
    }

    /// The parts that the build has, for the open build.
    fn render_parts(&self, source: &Source, cx: &Context<Self>) -> Div {
        let parts = &source.preview.parts;
        if parts.is_empty() {
            return muted("There's nothing to add from this build.", cx);
        }
        let session = self.session.read(cx);
        let open = session
            .build()
            .and_then(|build| build.session.active_build_name.as_deref())
            .map_or("your current build", name_of);
        let chosen = self.chosen_parts();
        actions_row()
            .gap(px(16.))
            .child(muted(format!("Add to {open}:"), cx))
            .children(parts.iter().map(|&part| {
                let label = part_label(part);
                div()
                    .debug_selector(move || format!("import-part-{label}"))
                    .child(
                        Checkbox::new(label, label, chosen.contains(&part)).on_change(cx.listener(
                            move |this, wanted: &bool, _, cx| {
                                this.choose_part(part, *wanted, cx);
                            },
                        )),
                    )
            }))
    }

    fn render_actions(&self, cx: &Context<Self>) -> Div {
        let source = self.source.as_ref();
        let shows_parts = source.is_some() && self.mode(cx) == ImportMode::Into;
        // The panel shows the error of an import under the build that it read.
        let failed = source.and(self.error()).map(str::to_owned);
        let row = actions_row()
            .gap(px(14.))
            .child(source.map_or_else(
                || self.render_state(cx),
                |source| Self::render_build(source, cx),
            ))
            .children(source.map(|source| self.render_modes(source, cx)))
            .child(
                Button::new("import-submit", "Import")
                    .icon(IconName::Import)
                    .primary()
                    .disabled(!self.can_submit(cx))
                    .on_click(cx.listener(|this, _, _, cx| this.submit(cx))),
            );
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(row)
            .when(shows_parts, |el| {
                el.children(source.map(|source| self.render_parts(source, cx)))
            })
            .children(failed.map(|error| div().text_color(colors::danger()).child(error)))
    }
}

impl Render for ImportPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let is_empty = self.code_box.read(cx).input().is_empty();
        let field = div()
            .debug_selector(|| "import-field".to_owned())
            .flex_1()
            .min_w_0()
            .child(self.code_box.clone());
        let action = if is_empty {
            Button::new("import-file", "Open a file\u{2026}")
                .icon(IconName::FolderOpen)
                .on_click(cx.listener(|_, _, _, cx| cx.emit(ImportPanelEvent::ChooseFile)))
        } else {
            Button::new("import-clear", "Clear")
                .icon_only(IconName::X)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.code_box.update(cx, |code, cx| code.set_text("", cx));
                }))
        };
        div()
            .debug_selector(|| "import-panel".to_owned())
            .flex()
            .flex_none()
            .flex_col()
            .gap(px(14.))
            .px(px(18.))
            .py(px(16.))
            .rounded(theme.border.panel_radius)
            .border_1()
            .border_color(theme.colors.hairline)
            .bg(theme.colors.surface)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(field)
                    .child(action),
            )
            .child(if is_empty {
                muted(
                    format!(
                        "Works with Path of Building codes, build links, XML files, and PoE 2 \
                         .build files. You can also press {} on any page.",
                        mod_key("V")
                    ),
                    cx,
                )
                .text_size(theme.text.small)
            } else {
                self.render_actions(cx)
            })
    }
}
