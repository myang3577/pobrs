//! The header bar.

use gpui::{
    AnyElement, App, Context, FontWeight, IntoElement, Render, Role, SharedString, Window, div,
    prelude::*, px,
};
use pob_session::BuildView;
use rubigo::{Button, FocusableRow, Icon, IconName, TextTooltip, Theme};

use super::game_metadata::{display_build_name, game_label, game_name};
use super::portrait::{Portrait, render_portrait};
use super::{
    AtlasSubject, DocumentCommands, HeaderEvent, HeaderPopover, HeaderSubject, HeaderView,
    current_class_name,
};
use crate::widgets::colors;
use crate::widgets::context_menu::mod_key;

/// The height of the header in pixels.
const HEADER_HEIGHT_PX: f32 = 56.;
const PORTRAIT_PX: f32 = 38.;
const FIND_WIDTH_PX: f32 = 210.;

impl DocumentCommands {
    fn of_build(build: &BuildView) -> Self {
        let session = &build.session;
        Self {
            can_undo: session.can_undo,
            can_redo: session.can_redo,
            can_save: session.active_build_name.is_none() || session.is_dirty,
        }
    }
}

impl HeaderView {
    /// The portrait of the open build.
    #[must_use]
    pub fn portrait(&self, cx: &App) -> Option<Portrait> {
        let session = self.session.read(cx);
        let build = session.build()?;
        let assets = session.build_session().assets();
        let manifest = assets.game_asset_manifest(build.game).ok()??;
        let class = current_class_name(build);
        let names = [build.ascend_class_name.as_deref(), Some(class.as_str())];
        Portrait::of(names.into_iter().flatten(), &manifest)
    }

    fn render_character_button(
        &self,
        build: &BuildView,
        window: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let theme = Theme::get(cx);
        let path = build
            .session
            .active_build_name
            .as_deref()
            .unwrap_or("Unnamed build");
        let tooltip: SharedString = path.to_owned().into();
        let portrait = self.portrait(cx);
        let is_open = self.popover == Some(HeaderPopover::Character);
        div()
            .relative()
            .flex()
            .min_w(px(120.))
            .child(
                div()
                    .id("header-build-name")
                    .debug_selector(|| "header-build-name".to_owned())
                    .role(Role::Button)
                    .aria_label("Character")
                    .aria_expanded(is_open)
                    .focusable_row(theme)
                    .flex()
                    .items_center()
                    .min_w_0()
                    .gap(px(10.))
                    .p(px(4.))
                    .pr(px(10.))
                    .rounded(theme.border.radius)
                    .cursor_pointer()
                    .hover(|style| style.bg(theme.colors.raised))
                    .when(is_open, |button| button.bg(theme.colors.raised))
                    .tooltip(move |_, cx| {
                        let text = tooltip.clone();
                        cx.new(|_| TextTooltip(text)).into()
                    })
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.toggle_popover(HeaderPopover::Character, window, cx);
                    }))
                    .child(
                        render_portrait(portrait.as_ref(), PORTRAIT_PX, theme)
                            .debug_selector(|| "header-portrait".to_owned()),
                    )
                    .child(render_title(
                        display_build_name(path),
                        build.session.is_dirty,
                        render_build_detail(build),
                        theme,
                    ))
                    .child(
                        Icon::new(IconName::ChevronDown)
                            .size(px(16.))
                            .color(theme.colors.text_muted),
                    ),
            )
            .when(is_open, |button| {
                let content = self.render_character(build, cx);
                button.child(self.render_popover(HeaderPopover::Character, content, window, cx))
            })
    }

    fn render_history(state: DocumentCommands, cx: &Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_none()
            .gap(px(4.))
            .child(
                Button::new("header-undo", "Undo")
                    .icon_only(IconName::Undo2)
                    .tooltip("Undo (Ctrl/Cmd+Z)")
                    .disabled(!state.can_undo)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(HeaderEvent::Undo))),
            )
            .child(
                Button::new("header-redo", "Redo")
                    .icon_only(IconName::Redo2)
                    .tooltip("Redo (Ctrl/Cmd+Shift+Z)")
                    .disabled(!state.can_redo)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(HeaderEvent::Redo))),
            )
    }

    fn render_find(cx: &Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        div()
            .id("header-find")
            .debug_selector(|| "header-find".to_owned())
            .role(Role::Button)
            .aria_label("Find anything")
            .focusable_row(theme)
            .flex()
            .items_center()
            .gap(px(8.))
            .w(px(FIND_WIDTH_PX))
            .min_w(px(80.))
            .h(px(34.))
            .px(px(10.))
            .overflow_hidden()
            .whitespace_nowrap()
            .rounded(theme.border.radius)
            .bg(theme.colors.background)
            .border_1()
            .border_color(theme.colors.border_strong)
            .text_color(theme.colors.text_muted)
            .cursor_pointer()
            .hover(|style| style.text_color(theme.colors.text))
            .on_click(cx.listener(|_, _, _, cx| cx.emit(HeaderEvent::OpenQuickSwitcher)))
            .child(
                Icon::new(IconName::Search)
                    .size(px(16.))
                    .color(theme.colors.text_muted),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .text_ellipsis()
                    .child("Find anything"),
            )
            .child(div().text_size(theme.text.small).child(mod_key("K")))
    }

    fn render_save(tooltip: &'static str, state: DocumentCommands, cx: &Context<Self>) -> Button {
        Button::new("header-save", "Save")
            .icon(IconName::Save)
            .primary()
            .tooltip(tooltip)
            .disabled(!state.can_save)
            .on_click(cx.listener(|_, _, _, cx| cx.emit(HeaderEvent::Save)))
    }

    /// The button of `popover`, with the popover under it while it is open.
    fn render_popover_button(
        &self,
        popover: HeaderPopover,
        button: Button,
        content: AnyElement,
        window: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let is_open = self.popover == Some(popover);
        let button = button
            .pressed(is_open)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.toggle_popover(popover, window, cx);
            }));
        div().relative().child(button).when(is_open, |place| {
            place.child(self.render_popover(popover, content, window, cx))
        })
    }

    fn render_build_side(
        &self,
        build: &BuildView,
        window: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .flex()
            .flex_none()
            .gap(px(8.))
            .child(
                self.render_popover_button(
                    HeaderPopover::Agent,
                    Button::new("header-agent", "Agent")
                        .icon(IconName::Bot)
                        .tooltip("Connect an agent and see its changes"),
                    self.agent.clone().into_any_element(),
                    window,
                    cx,
                ),
            )
            .child(
                self.render_popover_button(
                    HeaderPopover::Share,
                    Button::new("header-share", "Share")
                        .icon(IconName::Share2)
                        .tooltip("Copy a code or a link, or save a file"),
                    self.share.clone().into_any_element(),
                    window,
                    cx,
                ),
            )
            .child(Self::render_save(
                "Save build (Ctrl/Cmd+S)",
                DocumentCommands::of_build(build),
                cx,
            ))
    }

    fn render_atlas_side(atlas: &AtlasSubject, cx: &Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_none()
            .gap(px(8.))
            .child(
                Button::new("header-library", "Atlas trees")
                    .icon(IconName::FolderOpen)
                    .tooltip("Atlas home page")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(HeaderEvent::OpenLibrary))),
            )
            .child(
                Button::new("header-save-as", "Save as\u{2026}")
                    .disabled(!atlas.is_named)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(HeaderEvent::OpenSaveAs))),
            )
            .child(Self::render_save(
                "Save atlas tree (Ctrl/Cmd+S)",
                atlas.commands,
                cx,
            ))
    }

    fn render_missing_data(cx: &Context<Self>) -> impl IntoElement {
        div().flex_none().text_color(colors::warn()).child(
            Button::new("header-missing-data", "Game data is not loaded")
                .icon(IconName::TriangleAlert)
                .on_click(cx.listener(|_, _, _, cx| cx.emit(HeaderEvent::ShowDataStatus))),
        )
    }
}

impl Render for HeaderView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let session = self.session.read(cx);
        let game = session.active_game();
        let missing_data = session.status().is_some() && !session.is_data_loaded(game);
        let build = session.build();
        let bar = div()
            .debug_selector(|| "header".to_owned())
            .flex()
            .flex_none()
            .items_center()
            .h(px(HEADER_HEIGHT_PX))
            .gap(px(8.))
            .px(px(14.))
            .bg(theme.colors.surface)
            .border_b_1()
            .border_color(theme.colors.hairline)
            .font_family(theme.text.family.clone())
            .text_size(theme.text.size)
            .text_color(theme.colors.text);
        let bar = match (&self.subject, build) {
            (HeaderSubject::Build, Some(build)) => bar
                .child(self.render_character_button(build, window, cx))
                .child(Self::render_history(DocumentCommands::of_build(build), cx)),
            (HeaderSubject::Atlas(atlas), _) => bar
                .child(
                    div()
                        .debug_selector(|| "atlas-name".to_owned())
                        .min_w(px(120.))
                        .child(render_title(
                            &atlas.name,
                            atlas.is_dirty,
                            div().child(atlas.detail.clone()),
                            theme,
                        )),
                )
                .child(Self::render_history(atlas.commands, cx)),
            (HeaderSubject::Crafting(item), _) => bar
                .child(
                    div()
                        .debug_selector(|| "crafting-name".to_owned())
                        .min_w(px(120.))
                        .child(render_title(
                            &item.name,
                            false,
                            div().child(item.detail.clone()),
                            theme,
                        )),
                )
                .child(Self::render_history(item.commands, cx)),
            (HeaderSubject::Library | HeaderSubject::Build, _) => bar.child(
                div()
                    .debug_selector(|| "header-game-name".to_owned())
                    .font_family(theme.text.heading_family.clone())
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(theme.text.heading)
                    .child(game_name(game)),
            ),
        };
        bar.child(div().flex_1())
            .when(missing_data, |bar| bar.child(Self::render_missing_data(cx)))
            .child(Self::render_find(cx))
            .map(|bar| match (&self.subject, build) {
                (HeaderSubject::Build, Some(build)) => {
                    bar.child(self.render_build_side(build, window, cx))
                }
                (HeaderSubject::Atlas(atlas), _) => bar.child(Self::render_atlas_side(atlas, cx)),
                (HeaderSubject::Library | HeaderSubject::Build | HeaderSubject::Crafting(_), _) => {
                    bar
                }
            })
    }
}

/// The name of a document over a line of details. A gold dot marks unsaved changes.
fn render_title(
    name: &str,
    is_dirty: bool,
    detail: impl IntoElement,
    theme: &Theme,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .min_w_0()
        .line_height(px(19.))
        .whitespace_nowrap()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(
                    div()
                        .debug_selector(|| "header-title".to_owned())
                        .min_w_0()
                        .overflow_hidden()
                        .text_ellipsis()
                        .child(name.to_owned()),
                )
                .when(is_dirty, |title| {
                    title.child(
                        div()
                            .debug_selector(|| "header-dirty".to_owned())
                            .flex_none()
                            .size(px(7.))
                            .rounded_full()
                            .bg(colors::warn()),
                    )
                }),
        )
        .child(
            div()
                .overflow_hidden()
                .text_ellipsis()
                .text_size(px(13.))
                .text_color(theme.colors.text_muted)
                .child(detail),
        )
}

/// The game, the level, and the passive points of `build`. Too many points show in red.
fn render_build_detail(build: &BuildView) -> impl IntoElement {
    let counts = build.allocation_counts.as_ref();
    div()
        .flex()
        .child(format!("{}, level {}", game_label(build.game), build.level))
        .children(counts.map(|counts| {
            let max = counts.max_points as usize;
            let used = counts.budget_points;
            div()
                .debug_selector(|| "header-build-points".to_owned())
                .when(max > 0 && used > max, |points| {
                    points.text_color(colors::stat_negative())
                })
                .child(format!(", {used} of {max} points"))
        }))
}
