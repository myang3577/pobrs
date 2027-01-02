//! The filters of a price check: the facts of the item as buttons, and its stats as rows.

use gpui::{App, Context, Div, Entity, Role, Toggled, Window, div, prelude::*, px};
use pob_session::import::trade::price_check::{FactIcon, PriceFilter};
use rubigo::{Checkbox, FocusableRow, NumberField, Tab, Tabs, Theme};

use super::view::{section, warning};
use super::{PricePopup, text};
use crate::assets::item_art::render_art_icon;

/// The smallest height of a stat.
const STAT_HEIGHT: f32 = 32.;
/// The space on the left side of a slider, which starts below the text of its stat.
const SLIDER_INDENT: f32 = 24.;
/// The opacity of the slider of a stat that is off.
const OFF_OPACITY: f32 = 0.4;
/// The width of the field of a value.
const FIELD_WIDTH: f32 = 52.;
/// The size of the icon of a fact.
const ICON_SIZE: f32 = 18.;
/// The width of the field in the button of a fact.
const FACT_FIELD_WIDTH: f32 = 40.;

fn color(filter: &PriceFilter, cx: &App) -> gpui::Hsla {
    let colors = &Theme::get(cx).colors;
    if filter.on {
        colors.text
    } else {
        colors.text_muted
    }
}

impl PricePopup {
    /// The fields for the lowest and the highest value of the filter `index`.
    fn value_fields(&self, index: usize, width: f32) -> impl Iterator<Item = Div> + use<> {
        let fields = &self.fields[index];
        let field = move |name: &'static str, field: &Entity<NumberField>| {
            div()
                .debug_selector(move || format!("price-{name}-{index}"))
                .flex_none()
                .w(px(width))
                .child(field.clone())
        };
        let min = fields.min.as_ref().map(|min| field("min", min));
        let max = fields.max.as_ref().map(|max| field("max", max));
        min.into_iter().chain(max)
    }

    /// A fact of the item, such as its item level. A click on the name turns its filter on or off.
    fn fact(&self, index: usize, window: &Window, cx: &mut Context<Self>) -> Div {
        let filter = &self.item.shown.check.filters[index];
        let is_unused = matches!(filter.icon, Some(FactIcon::Unused(_)));
        // The box keeps its place while the art loads, so that the buttons do not move.
        let icon = self.item.shown.fact_icons[index].as_ref().map(|path| {
            div()
                .debug_selector(move || format!("price-fact-icon-{index}"))
                .flex_none()
                .size(px(ICON_SIZE))
                .children(render_art_icon(path, ICON_SIZE, is_unused, window, cx))
        });
        let theme = Theme::get(cx);
        let on = filter.on;
        let name = div()
            .id(("price-filter", index))
            .debug_selector(move || format!("price-filter-{index}"))
            .role(Role::Button)
            .aria_label(filter.text.clone())
            .aria_toggled(Toggled::from(on))
            .focusable_row(theme)
            .flex()
            .items_center()
            .gap(px(5.))
            .min_h(px(24.))
            .px(px(8.))
            .cursor_pointer()
            .hover(|name| name.text_color(theme.colors.text))
            .on_click(cx.listener(move |popup, _, _, cx| popup.switch_filter(index, !on, cx)))
            .children(icon)
            .child(filter.text.clone());
        div()
            .flex()
            .flex_none()
            .items_center()
            .rounded(theme.border.radius)
            .bg(if on {
                theme.controls.button.bg.selected
            } else {
                theme.colors.raised
            })
            .text_color(color(filter, cx))
            .when(on, |fact| {
                fact.debug_selector(|| format!("price-fact-on-{index}"))
            })
            .child(name)
            .children(self.value_fields(index, FACT_FIELD_WIDTH))
    }

    /// A stat of the item with the slider of its value, and a line below it.
    fn stat(&self, index: usize, cx: &Context<Self>) -> Div {
        let filter = &self.item.shown.check.filters[index];
        let theme = Theme::get(cx);
        let check = Checkbox::new(("price-filter", index), filter.text.clone(), filter.on)
            .text_size(theme.text.small)
            .text_color(color(filter, cx))
            .on_change(cx.listener(move |popup, on, _, cx| popup.switch_filter(index, *on, cx)));
        let opacity = if filter.on { 1. } else { OFF_OPACITY };
        let slider = self.fields[index].slider.as_ref().map(|slider| {
            div()
                .opacity(opacity)
                .pl(px(SLIDER_INDENT))
                .pb(px(4.))
                .flex()
                .child(
                    div()
                        .debug_selector(move || format!("price-slider-track-{index}"))
                        .child(slider.clone()),
                )
        });
        div()
            .flex()
            .items_center()
            .gap(px(4.))
            .min_h(px(STAT_HEIGHT))
            .py(px(2.))
            .border_b(theme.border.width)
            .border_color(theme.colors.hairline)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .pr(px(4.))
                    .child(
                        div()
                            .debug_selector(move || format!("price-filter-{index}"))
                            .child(check),
                    )
                    .children(slider),
            )
            .children(self.value_fields(index, FIELD_WIDTH))
    }

    /// The mod lines that the search leaves out.
    fn unknown(&self, cx: &App) -> Option<Div> {
        let (title, text) = text::unknown_mods(&self.item.shown.check.unknown)?;
        let warning = warning(title, text, cx).mt(px(8.));
        Some(warning.debug_selector(|| "price-unknown".to_owned()))
    }

    /// The choice between the search for the stats of the item and the one for its base.
    fn searches(&self, cx: &Context<Self>) -> Option<Tabs> {
        self.item.other.as_ref()?;
        let text_size = Theme::get(cx).text.small;
        let tab = |id: &'static str, label: &'static str, is_base: bool| {
            Tab::new(id, label)
                .text_size(text_size)
                .selected(self.item.shows_base() == is_base)
                .on_click(cx.listener(move |popup, _, window, cx| {
                    popup.show_base(is_base, window, cx);
                }))
        };
        let tabs = Tabs::new("price-searches")
            .flex_none()
            .mb(px(8.))
            .child(tab("price-search-stats", "Stats", false))
            .child(tab("price-search-base", "Base item", true));
        Some(tabs)
    }

    pub(super) fn filters(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let filters = &self.item.shown.check.filters;
        let (facts, stats): (Vec<usize>, Vec<usize>) =
            (0..filters.len()).partition(|index| filters[*index].is_fact);
        let facts = (!facts.is_empty()).then(|| {
            div()
                .flex()
                .flex_wrap()
                .gap(px(6.))
                .pb(px(4.))
                .children(facts.into_iter().map(|index| self.fact(index, window, cx)))
        });
        section()
            .children(self.searches(cx))
            .children(facts)
            .children(stats.into_iter().map(|index| self.stat(index, cx)))
            .children(self.unknown(cx))
    }
}
