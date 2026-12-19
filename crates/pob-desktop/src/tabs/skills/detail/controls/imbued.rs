//! `PoE` 1 Imbued Support combobox logic and rendering for [`super::GroupHeaderControls`].

use std::rc::Rc;

use gpui::{
    AnyElement, Context, Entity, IntoElement, MouseButton, ParentElement, SharedString, Styled,
    anchored, deferred, div, point, prelude::*, px,
};
use rubigo::{Button, TextInput, TextInputEvent, Theme};

use super::super::previews::bounds_probe;
use super::GroupHeaderControls;
use rubigo::TextTooltip;

const IMBUED_WIDTH_PX: f32 = 250.0;

impl GroupHeaderControls {
    pub(super) fn on_imbued_event(
        &mut self,
        input: &Entity<TextInput>,
        event: TextInputEvent,
        cx: &mut Context<Self>,
    ) {
        if self.suppress_input {
            return;
        }
        match event {
            TextInputEvent::Change => {
                if !self.is_imbued_disabled() {
                    self.imbued_open = true;
                }
                if self.imbued_edit.is_none()
                    && let Some(id) = self.identity
                {
                    let original = self.group.as_ref().and_then(|g| g.imbued_support.clone());
                    self.imbued_edit = Some((id, original));
                }
                let raw = input.read(cx).text().trim().to_owned();
                if let Some(matched) = self.find_imbued_match(&raw) {
                    self.apply_imbued_if_changed(Some(matched), cx);
                }
                cx.notify();
            }
            TextInputEvent::Submit => {
                self.imbued_open = false;
                self.commit_imbued(cx);
                cx.notify();
            }
            TextInputEvent::Cancel => {
                self.imbued_open = false;
                self.imbued_edit = None;
                if let Some(group) = self.group.clone() {
                    self.sync_inputs(&group, true, cx);
                }
                cx.notify();
            }
        }
    }

    pub(super) fn commit_imbued(&mut self, cx: &mut Context<Self>) {
        let Some((target, original)) = self.imbued_edit.take() else {
            return;
        };
        if !target.is_current_in(self.session.read(cx)) {
            return;
        }
        let trimmed = self.imbued_input.read(cx).text().trim().to_owned();
        if trimmed.is_empty() {
            if original.is_some() {
                let gi = target.group_index;
                self.session
                    .update(cx, |session, cx| session.set_imbued_support(gi, None, cx));
            }
        } else if let Some(matched) = self.find_imbued_match(&trimmed) {
            if original.as_deref() != Some(matched.as_str()) {
                let gi = target.group_index;
                self.session.update(cx, |session, cx| {
                    session.set_imbued_support(gi, Some(matched), cx);
                });
            }
        } else if let Some(group) = self.group.clone() {
            self.sync_inputs(&group, true, cx);
        }
    }

    fn find_imbued_match(&self, trimmed: &str) -> Option<String> {
        if trimmed.is_empty() {
            return None;
        }
        let lower = trimmed.to_ascii_lowercase();
        self.catalog
            .iter()
            .find(|g| g.can_imbue && g.name.to_ascii_lowercase() == lower)
            .map(|g| g.name.clone())
    }

    fn apply_imbued_if_changed(&self, next: Option<String>, cx: &mut Context<Self>) {
        let current = self
            .group
            .as_ref()
            .and_then(|g| g.imbued_support.as_deref());
        if current != next.as_deref() {
            let gi = self.group_index;
            self.session
                .update(cx, |session, cx| session.set_imbued_support(gi, next, cx));
        }
    }

    pub(super) fn render_imbued_row(&self, cx: &Context<Self>) -> AnyElement {
        let theme = Theme::get(cx);
        let disabled = self.is_imbued_disabled();
        let gi = self.group_index;
        let dropdown = self.render_imbued_dropdown(disabled, gi, cx);

        div()
            .id(SharedString::from(format!("imbued-support-row-{gi}")))
            .flex()
            .items_end()
            .gap(px(6.))
            .tooltip(|_, cx| {
                cx.new(|_| {
                    TextTooltip(SharedString::from(
                        "\"Socketed in\" item must be set in order to add an imbued support.\n\
                         Only one imbued support is allowed per item.",
                    ))
                })
                .into()
            })
            .child(super::render::stacked_label_field(
                "Imbued Support:",
                div()
                    .debug_selector(|| "skills-imbued-input".to_owned())
                    .relative()
                    .w(px(IMBUED_WIDTH_PX))
                    .child(bounds_probe(Rc::clone(&self.imbued_bounds)))
                    .child(self.imbued_input.clone())
                    .when_some(dropdown, ParentElement::child),
                theme,
            ))
            .child(
                Button::new(SharedString::from(format!("imbued-remove-{gi}")), "x")
                    .compact()
                    .tooltip("Remove this imbued support.")
                    .w(px(20.))
                    .h(px(20.))
                    .disabled(disabled)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.imbued_open = false;
                        this.imbued_edit = None;
                        this.session
                            .update(cx, |session, cx| session.set_imbued_support(gi, None, cx));
                    })),
            )
            .into_any_element()
    }

    fn render_imbued_dropdown(
        &self,
        disabled: bool,
        gi: usize,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        if !self.imbued_open || disabled {
            return None;
        }
        let query = self
            .imbued_input
            .read(cx)
            .text()
            .trim()
            .to_ascii_lowercase();
        let suggestions: Vec<String> = self
            .catalog
            .iter()
            .filter(|g| g.can_imbue && g.name.to_ascii_lowercase().contains(&query))
            .take(12)
            .map(|g| g.name.clone())
            .collect();
        if suggestions.is_empty() {
            return None;
        }
        let theme = Theme::get(cx);
        let bounds = self.imbued_bounds.get();
        Some(
            deferred(
                anchored()
                    .position(point(bounds.left(), bounds.bottom()))
                    .snap_to_window_with_margin(px(6.))
                    .child(
                        div()
                            .id(SharedString::from(format!("imbued-dropdown-{gi}")))
                            .w(px(IMBUED_WIDTH_PX))
                            .max_h(px(220.))
                            .overflow_y_scroll()
                            .bg(theme.colors.background)
                            .border_1()
                            .border_color(theme.colors.border_strong)
                            .flex()
                            .flex_col()
                            .children(suggestions.into_iter().enumerate().map(|(i, name)| {
                                let pick_name = name.clone();
                                div()
                                    .id(SharedString::from(format!("imbued-opt-{gi}-{i}")))
                                    .debug_selector(move || format!("skills-imbued-opt-{i}"))
                                    .px(px(6.))
                                    .py(px(2.))
                                    .text_size(theme.text.compact)
                                    .cursor_pointer()
                                    .hover(|s| s.bg(theme.colors.selection_fill))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.imbued_open = false;
                                            this.imbued_edit = None;
                                            let chosen = pick_name.clone();
                                            this.suppress_input = true;
                                            this.imbued_input.update(cx, |input, cx| {
                                                input.set_text(chosen.clone(), cx);
                                            });
                                            this.suppress_input = false;
                                            this.session.update(cx, |session, cx| {
                                                session.set_imbued_support(gi, Some(chosen), cx);
                                            });
                                            cx.notify();
                                        }),
                                    )
                                    .child(name)
                            })),
                    ),
            )
            .with_priority(rubigo::layers::POPOVER)
            .into_any_element(),
        )
    }
}
