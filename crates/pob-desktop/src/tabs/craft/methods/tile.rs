//! A tile of a method and its tooltip.

use gpui::{
    AnyElement, AppContext, Context, IntoElement, ParentElement, Render, SharedString, Styled,
    Window, div, prelude::*, px,
};
use pob_craft::method::{Method, MethodGroup};
use rubigo::{FocusableRow, IconName, Theme, Tooltip, outline};

use super::catalog::Entry;
use super::{Craft, MethodList, TILE_PADDING};
use crate::widgets::colors;

/// Side of the art of a tile.
const ART_SIDE: f32 = 34.;
/// Side of the art of an omen on a tile.
const OMEN_SIDE: f32 = 20.;
/// Width of the tooltip.
const TOOLTIP_WIDTH: f32 = 360.;

/// The tooltip: the name, the description, the cost, and why the method is blocked or an estimate.
#[derive(Clone)]
struct MethodTooltip {
    name: SharedString,
    description: SharedString,
    cost: SharedString,
    price: SharedString,
    blocked: Option<SharedString>,
    reasons: Vec<SharedString>,
}

impl Render for MethodTooltip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let line = |text: SharedString| (!text.is_empty()).then(|| div().child(text));
        Tooltip::new()
            .max_w(px(TOOLTIP_WIDTH))
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .font_weight(theme.text.section_weight)
                    .child(self.name.clone()),
            )
            .children(line(self.description.clone()))
            .children(line(self.cost.clone()))
            .children(line(self.price.clone()))
            .children(
                self.blocked
                    .clone()
                    .map(|text| div().text_color(theme.colors.danger).child(text)),
            )
            .children(
                self.reasons
                    .iter()
                    .map(|text| div().text_color(colors::warn()).child(text.clone())),
            )
    }
}

/// The icon of a method without art.
const fn group_icon(group: MethodGroup) -> IconName {
    match group {
        MethodGroup::Bench => IconName::Hammer,
        MethodGroup::Hidden => IconName::Eye,
        _ => IconName::Sparkles,
    }
}

impl MethodList {
    fn tooltip(&self, entry: &Entry, cx: &Context<Self>) -> MethodTooltip {
        let (cost, price) = if entry.cost.is_empty() {
            ("Costs nothing".to_owned(), String::new())
        } else {
            let prices = self.state.read(cx).prices();
            let price = prices.unit.text(prices.total(&entry.cost).amount);
            (
                format!("Uses {}", entry.cost_text),
                format!("Price: {price}"),
            )
        };
        MethodTooltip {
            name: entry.name.clone().into(),
            description: entry.description.clone().into(),
            cost: cost.into(),
            price: price.into(),
            blocked: entry.blocked.map(|reason| reason.to_string().into()),
            reasons: entry
                .reasons
                .iter()
                .map(|reason| reason.text().into())
                .collect(),
        }
    }

    /// The tile of `entry`, which is at `at` of the catalog.
    pub(super) fn render_tile(
        &self,
        at: usize,
        entry: &Entry,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let arts = self.state.read(cx).art();
        let icon = group_icon(entry.group);
        let art = arts.draw(entry.art.as_deref(), ART_SIDE, icon, window, cx);
        let omens: Vec<AnyElement> = entry_omens(entry)
            .iter()
            .map(|omen| arts.draw(Some(omen), OMEN_SIDE, IconName::Sparkles, window, cx))
            .collect();
        let tooltip = self.tooltip(entry, cx);
        let chosen = entry
            .fossil()
            .is_some_and(|fossil| self.fossils.iter().any(|own| own == fossil));
        let blocked = entry.blocked.is_some();
        let detail = match entry.blocked {
            Some(reason) => reason.to_string(),
            // The description of a bench option or a Harvest craft is its name, so its cost shows.
            None if entry.description.is_empty() => entry.cost_text.clone(),
            None => entry.description.replace('\n', ", "),
        };
        let theme = Theme::get(cx);
        let selector = SharedString::from(format!("craft-method-{}", entry.name));
        div()
            .id(("craft-method", at))
            .debug_selector(move || selector.to_string())
            .role(gpui::Role::Button)
            .aria_label(entry.name.clone())
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(TILE_PADDING))
            .rounded(theme.border.radius)
            .bg(theme.colors.raised)
            // A method can block its own tile. The tile keeps the focus, so that the keys still
            // work.
            .when(blocked, |tile| {
                tile.focusable().opacity(theme.controls.disabled_opacity)
            })
            .when(!blocked, |tile| {
                let catalog = std::rc::Rc::clone(&self.catalog);
                tile.focusable_row(theme)
                    .cursor_pointer()
                    .hover(|style| style.bg(theme.controls.button.bg.hover))
                    .on_click(cx.listener(move |list, _, _, cx| {
                        if let Some(entry) = catalog.entries.get(at) {
                            list.pick(entry, cx);
                        }
                    }))
            })
            .when(chosen, |tile| {
                tile.shadow(outline(theme.colors.accent, theme.border.focus_width))
            })
            .child(art)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().child(entry.name.clone()))
                    .child(
                        div()
                            .truncate()
                            .text_size(theme.text.small)
                            .text_color(theme.colors.text_muted)
                            .child(detail),
                    ),
            )
            .children(omens)
            .tooltip(move |_, cx| cx.new(|_| tooltip.clone()).into())
            .into_any_element()
    }
}

/// The omens that the method of `entry` uses.
fn entry_omens(entry: &Entry) -> &[String] {
    match &entry.craft {
        Craft::Method(Method::Poe2(method)) => method.omens(),
        Craft::Method(Method::Poe1(_)) | Craft::NewValues => &[],
    }
}
