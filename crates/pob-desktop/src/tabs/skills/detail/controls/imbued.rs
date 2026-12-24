//! `PoE` 1 Imbued Support combobox logic and rendering for [`super::GroupHeaderControls`].

use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Div, Entity, IntoElement, KeyDownEvent, MouseButton, ParentElement,
    SharedString, Styled, Window, anchored, deferred, div, point, prelude::*, px,
};
use pob_build::GemOption;
use pob_format::search::SearchQuery;
use rubigo::{Button, IconName, TextInput, TextInputEvent, Theme};

use super::super::gem_icon::{LIST_ICON_PX, gem_art_manifest, gem_icon};
use super::super::previews::bounds_probe;
use super::GroupHeaderControls;
use rubigo::TextTooltip;

const IMBUED_WIDTH_PX: f32 = 230.0;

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
                self.imbued_highlight = None;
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
                let highlighted = self
                    .imbued_highlight
                    .filter(|_| self.imbued_open)
                    .and_then(|index| self.imbued_suggestions(cx).into_iter().nth(index))
                    .map(|gem| gem.name.clone());
                if let Some(name) = highlighted {
                    self.pick_imbued(name, cx);
                } else {
                    self.imbued_open = false;
                    self.commit_imbued(cx);
                }
                cx.notify();
            }
            TextInputEvent::Cancel => {
                self.imbued_open = false;
                self.imbued_highlight = None;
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

    /// Up and Down move the highlight through the suggestions; Down also opens them.
    pub(super) fn on_imbued_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let delta: isize = match event.keystroke.key.as_str() {
            "down" => 1,
            "up" => -1,
            _ => return,
        };
        if event.keystroke.modifiers.modified() || self.is_imbued_disabled() {
            return;
        }
        cx.stop_propagation();
        if !self.imbued_open {
            self.imbued_open = delta > 0;
            cx.notify();
            return;
        }
        let count = self.imbued_suggestions(cx).len();
        if count == 0 {
            return;
        }
        let last = count - 1;
        let next = match (self.imbued_highlight, delta > 0) {
            (None, true) => 0,
            (None, false) => last,
            (Some(index), true) => (index + 1).min(last),
            (Some(index), false) => index.saturating_sub(1),
        };
        self.imbued_highlight = Some(next);
        self.imbued_scroll.scroll_to_item(next);
        cx.notify();
    }

    /// The supports that can be imbued whose name matches the typed search.
    fn imbued_suggestions(&self, cx: &App) -> Vec<&GemOption> {
        let query = SearchQuery::parse(self.imbued_input.read(cx).text());
        self.catalog
            .iter()
            .filter(|g| g.can_imbue && query.matches_text(&[&g.name]))
            .collect()
    }

    /// Sets the imbued support to the suggestion `name` and closes the suggestions.
    fn pick_imbued(&mut self, name: String, cx: &mut Context<Self>) {
        self.imbued_open = false;
        self.imbued_highlight = None;
        self.imbued_edit = None;
        self.suppress_input = true;
        self.imbued_input
            .update(cx, |input, cx| input.set_text(name.clone(), cx));
        self.suppress_input = false;
        let gi = self.group_index;
        self.session.update(cx, |session, cx| {
            session.set_imbued_support(gi, Some(name), cx);
        });
        cx.notify();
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

    pub(super) fn render_imbued_support(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let disabled = self.is_imbued_disabled();
        let gi = self.group_index;
        let dropdown = self.render_imbued_dropdown(disabled, gi, window, cx);
        let theme = Theme::get(cx);

        div()
            .id(SharedString::from(format!("imbued-support-row-{gi}")))
            .flex()
            .items_end()
            .gap(px(4.))
            .tooltip(|_, cx| {
                cx.new(|_| {
                    TextTooltip(SharedString::from(
                        "\"Socketed in\" item must be set in order to add an imbued support.\n\
                         Only one imbued support is allowed per item.",
                    ))
                })
                .into()
            })
            .child(super::render::labeled_field(
                "Imbued support",
                div()
                    .debug_selector(|| "skills-imbued-input".to_owned())
                    .relative()
                    .w(px(IMBUED_WIDTH_PX))
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                        this.on_imbued_key(event, cx);
                    }))
                    .child(bounds_probe(Rc::clone(&self.imbued_bounds)))
                    .child(self.imbued_input.clone())
                    .when_some(dropdown, ParentElement::child),
                theme,
            ))
            .child(
                Button::new(
                    SharedString::from(format!("imbued-remove-{gi}")),
                    "Remove this imbued support.",
                )
                .icon_only(IconName::X)
                .compact()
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
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.imbued_open || disabled {
            return None;
        }
        let suggestions = self.imbued_suggestions(cx);
        if suggestions.is_empty() {
            return None;
        }
        let manifest = gem_art_manifest(&self.session, cx);
        let rows: Vec<(&GemOption, Div)> = suggestions
            .into_iter()
            .map(|gem| {
                let base_id = Some(gem.base_id.as_str());
                let icon = gem_icon(manifest.as_deref(), base_id, LIST_ICON_PX, window, cx);
                (gem, icon)
            })
            .collect();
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
                            .track_scroll(&self.imbued_scroll)
                            .bg(theme.colors.background)
                            .border_1()
                            .border_color(theme.colors.border_strong)
                            .flex()
                            .flex_col()
                            .children(rows.into_iter().enumerate().map(|(i, (gem, icon))| {
                                let pick_name = gem.name.clone();
                                let highlighted = self.imbued_highlight == Some(i);
                                div()
                                    .id(SharedString::from(format!("imbued-opt-{gi}-{i}")))
                                    .debug_selector(move || format!("skills-imbued-opt-{i}"))
                                    .px(px(6.))
                                    .py(px(2.))
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .text_size(theme.text.compact)
                                    .cursor_pointer()
                                    .when(highlighted, |row| row.bg(theme.colors.selection_fill))
                                    .hover(|s| s.bg(theme.colors.selection_fill))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.pick_imbued(pick_name.clone(), cx);
                                        }),
                                    )
                                    .child(icon)
                                    .child(gem.name.clone())
                            })),
                    ),
            )
            .with_priority(rubigo::layers::POPOVER)
            .into_any_element(),
        )
    }
}
