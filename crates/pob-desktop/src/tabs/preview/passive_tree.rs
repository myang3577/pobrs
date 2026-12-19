//! The Passive Tree section of the Preview tab: the allocated keystones and notables over a
//! read-only tree of the active build.

use gpui::{
    AnyElement, App, AppContext, Context, Div, FontWeight, IntoElement, Window, div, prelude::*, px,
};
use pob_session::BuildView;
use pob_session::views::preview::{
    PreviewPassive, PreviewPassives, has_allocated_tree, preview_passives,
};
use rubigo::Theme;

use super::PreviewTab;
use super::render::{panel, titled_section};
use crate::tabs::tree::TreeTab;
use crate::widgets::colors;

/// Part of the window height that the tree takes (`60vh`).
const TREE_HEIGHT_RATIO: f32 = 0.6;
/// Lowest height of the tree (`22rem`).
const MIN_TREE_HEIGHT: f32 = 352.;

/// The kind of passive of a list, which sets the look of its names.
#[derive(Clone, Copy)]
enum PassiveKind {
    Keystone,
    Ascendancy,
    Notable,
}

fn render_chip(passive: &PreviewPassive<'_>, kind: PassiveKind, theme: &Theme) -> Div {
    let chip = div()
        .px(px(8.))
        .py(px(2.))
        .text_size(theme.text.small)
        .bg(colors::panel_raised())
        .border_1();
    match kind {
        PassiveKind::Keystone => chip
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme.colors.accent)
            .border_color(theme.colors.accent_line),
        PassiveKind::Ascendancy => chip.border_color(theme.colors.text_dim),
        PassiveKind::Notable => chip.border_color(colors::border()),
    }
    .child(passive.name.to_owned())
}

fn render_group(
    title: &'static str,
    passives: &[PreviewPassive<'_>],
    kind: PassiveKind,
    theme: &Theme,
) -> Option<Div> {
    if passives.is_empty() {
        return None;
    }
    let selector = format!(
        "preview-passives-{}",
        title.to_lowercase().replace(' ', "-")
    );
    Some(
        div()
            .debug_selector(move || selector)
            .flex()
            .flex_col()
            .gap(px(5.))
            .child(
                div()
                    .text_size(theme.text.small)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.colors.text_muted)
                    .child(title),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(5.))
                    .children(passives.iter().map(|p| render_chip(p, kind, theme))),
            ),
    )
}

fn render_lists(passives: &PreviewPassives<'_>, theme: &Theme) -> Option<Div> {
    if passives.is_empty() {
        return None;
    }
    let groups = [
        ("Keystones", &passives.keystones, PassiveKind::Keystone),
        (
            "Ascendancy Notables",
            &passives.ascendancy_notables,
            PassiveKind::Ascendancy,
        ),
        ("Notables", &passives.notables, PassiveKind::Notable),
    ];
    Some(
        panel(theme)
            .flex()
            .flex_col()
            .gap(px(10.))
            .px(px(12.))
            .py(px(10.))
            .children(
                groups
                    .into_iter()
                    .filter_map(|(title, list, kind)| render_group(title, list, kind, theme)),
            ),
    )
}

impl PreviewTab {
    /// Makes the tree of the section the first time that the shown tab has a tree to show.
    pub(super) fn ensure_tree(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let wanted = self.shown
            && self
                .session
                .read(cx)
                .build()
                .is_some_and(has_allocated_tree);
        if !wanted || self.tree.is_some() {
            return;
        }
        let session = self.session.clone();
        let tree = cx.new(|cx| TreeTab::preview(session, window, cx));
        // The lists take the names of the tree nodes when the tree loads.
        let subscription = cx.observe(&tree, |_, _, cx| cx.notify());
        self.tree = Some((tree, subscription));
    }

    /// The Passive Tree section. `None` when the active tree spec allocates one node or none.
    pub(super) fn render_passive_tree(
        &self,
        build: &BuildView,
        window: &Window,
        cx: &App,
    ) -> Option<AnyElement> {
        let (tree, _) = self.tree.as_ref().filter(|_| has_allocated_tree(build))?;
        let theme = Theme::get(cx);
        let nodes = tree.read(cx).tree.as_ref().map(|tree| &tree.data.nodes);
        let passives = preview_passives(build, |id| nodes.and_then(|nodes| nodes.get(&id)));
        let height = (window.viewport_size().height * TREE_HEIGHT_RATIO).max(px(MIN_TREE_HEIGHT));
        Some(
            titled_section("Passive Tree", "preview-passive-tree", theme)
                .children(render_lists(&passives, theme))
                .child(
                    div()
                        .debug_selector(|| "preview-tree-frame".to_owned())
                        .flex()
                        .flex_col()
                        .flex_none()
                        .h(height)
                        .overflow_hidden()
                        .border_1()
                        .border_color(theme.colors.hairline)
                        .child(tree.clone()),
                )
                .into_any_element(),
        )
    }
}
