//! The Atlas Master radio group, with `None` as its first option.

use gpui::{App, ElementId, Entity, IntoElement, Role, SharedString, Window, div, prelude::*, px};
use pob_data_gen::tree::atlas::AtlasMaster;
use rubigo::{Button, Theme};

use crate::atlas::controller::AtlasController;
use crate::widgets::colors;

#[derive(IntoElement)]
pub(super) struct MasterRadio {
    options: Vec<(Option<String>, SharedString)>,
    selected: Option<String>,
    controller: Entity<AtlasController>,
}

impl MasterRadio {
    pub(super) fn new(
        masters: &[AtlasMaster],
        selected: Option<String>,
        controller: Entity<AtlasController>,
    ) -> Self {
        let options = std::iter::once((None, "None".into()))
            .chain(
                masters
                    .iter()
                    .map(|master| (Some(master.id.clone()), master.name.clone().into())),
            )
            .collect();
        Self {
            options,
            selected,
            controller,
        }
    }
}

impl RenderOnce for MasterRadio {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = self
            .options
            .iter()
            .map(|(id, _)| {
                window
                    .use_keyed_state(
                        ElementId::Name(format!("{}-focus", option_id(id.as_deref())).into()),
                        cx,
                        |_, cx| cx.focus_handle(),
                    )
                    .read(cx)
                    .clone()
            })
            .collect::<Vec<_>>();
        let theme = Theme::get(cx);
        let buttons = self.options.iter().zip(&focus).map(|((id, name), focus)| {
            let checked = *id == self.selected;
            let button_id = ElementId::Name(option_id(id.as_deref()).into());
            let controller = self.controller.clone();
            let id = id.clone();
            Button::new(button_id, name.clone())
                .compact()
                .flex_1()
                .radio(checked, focus.clone())
                .when(checked, |button| {
                    button
                        .bg(theme.colors.text)
                        .text_color(theme.colors.background)
                })
                .on_click(move |_, _, cx| {
                    if !checked {
                        select_master(&controller, id.as_deref(), cx);
                    }
                })
        });
        div()
            .id("atlas-master-radio")
            .role(Role::RadioGroup)
            .aria_label("Atlas Master")
            .flex()
            .flex_none()
            .gap(px(2.))
            .mt(px(4.))
            .p(px(1.))
            .border_1()
            .border_color(colors::border())
            .children(buttons)
            .on_key_down(move |event, window, cx| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                let Some(current) = focus.iter().position(|handle| handle.is_focused(window))
                else {
                    return;
                };
                let len = focus.len();
                let next = match event.keystroke.key.as_str() {
                    "right" | "down" => (current + 1) % len,
                    "left" | "up" => (current + len - 1) % len,
                    _ => return,
                };
                cx.stop_propagation();
                if let (Some(handle), Some((id, _))) = (focus.get(next), self.options.get(next)) {
                    handle.focus(window, cx);
                    select_master(&self.controller, id.as_deref(), cx);
                }
            })
    }
}

fn option_id(id: Option<&str>) -> String {
    format!("atlas-master-{}", id.unwrap_or("none"))
}

fn select_master(controller: &Entity<AtlasController>, id: Option<&str>, cx: &mut App) {
    controller.update(cx, |controller, cx| controller.set_master(id, cx));
}
