//! The omens of a `PoE` 2 item: toggles that apply to the next method that they can change.

use gpui::{
    AnyElement, Context, Div, IntoElement, ParentElement, SharedString, Styled, Window, div,
    prelude::*, px,
};
use rubigo::{FocusableRow, IconName, TextTooltip, Theme, outline};

use super::MethodList;
use super::catalog::Omen;
use crate::widgets::form::muted;
use crate::widgets::form::toggle_button::ToggleButton;

/// Side of an omen button.
const BUTTON_SIDE: f32 = 38.;

impl MethodList {
    fn toggle_omen(&mut self, base_id: &str, cx: &mut Context<Self>) {
        if self.omens.iter().any(|own| own == base_id) {
            self.omens.retain(|own| own != base_id);
        } else {
            self.omens.push(base_id.to_owned());
        }
        self.reload(cx);
    }

    /// The omens of the open group and the chosen ones. `None` when there are none.
    pub(super) fn render_omens(&self, window: &Window, cx: &mut Context<Self>) -> Option<Div> {
        let catalog = std::rc::Rc::clone(&self.catalog);
        let is_chosen = |omen: &Omen| self.omens.contains(&omen.def.base_id);
        let shown: Vec<&Omen> = catalog
            .omens
            .iter()
            .filter(|omen| omen.groups.contains(&self.group) || is_chosen(omen))
            .collect();
        if shown.is_empty() {
            return None;
        }
        let names: Vec<&str> = shown
            .iter()
            .filter(|omen| is_chosen(omen))
            .map(|omen| omen.def.name.as_str())
            .collect();
        let text = if names.is_empty() {
            "Omens: choose the ones that the next method uses".to_owned()
        } else {
            format!("The next method uses {}", names.join(" and "))
        };
        let buttons: Vec<AnyElement> = shown
            .iter()
            .map(|omen| self.render_omen(omen, is_chosen(omen), window, cx))
            .collect();
        Some(
            div()
                .flex_none()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(muted(text, cx))
                .child(div().flex().flex_wrap().gap(px(6.)).children(buttons)),
        )
    }

    fn render_omen(
        &self,
        omen: &Omen,
        chosen: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let base_id = omen.def.base_id.clone();
        let side = BUTTON_SIDE - 8.;
        let art = self.state.read(cx).art();
        let art = art.draw(Some(&base_id), side, IconName::Sparkles, window, cx);
        let theme = Theme::get(cx);
        let mut tooltip = format!("{}\n{}", omen.def.name, omen.def.description);
        if omen.def.disabled {
            tooltip.push_str("\nThe current league does not have it.");
        }
        let tooltip = SharedString::from(tooltip);
        let selector = SharedString::from(format!("craft-omen-{}", omen.def.name));
        div()
            .id(selector.clone())
            .debug_selector(move || selector.to_string())
            .toggle_button(chosen)
            .aria_label(omen.def.name.clone())
            .focusable_row(theme)
            .size(px(BUTTON_SIDE))
            .flex()
            .items_center()
            .justify_center()
            .rounded(theme.border.radius)
            .bg(theme.colors.raised)
            .cursor_pointer()
            .hover(|style| style.bg(theme.controls.button.bg.hover))
            .when(chosen, |button| {
                button
                    .bg(theme.colors.selection_fill)
                    .shadow(outline(theme.colors.accent, theme.border.focus_width))
            })
            .on_click(cx.listener(move |list, _, _, cx| list.toggle_omen(&base_id, cx)))
            .tooltip(move |_, cx| cx.new(|_| TextTooltip(tooltip.clone())).into())
            .child(art)
            .into_any_element()
    }
}
