//! The dialog that chooses the imbued support of a `PoE` 1 socket group.

use std::ops::Range;

use gpui::{
    AnyElement, App, Context, Div, Entity, EventEmitter, Focusable, IntoElement, KeyDownEvent,
    MouseButton, ParentElement, Render, Role, ScrollStrategy, Stateful, Styled, Subscription, Task,
    UniformListScrollHandle, Window, div, prelude::*, px, uniform_list,
};
use pob_build::GemOption;
use pob_format::search::SearchQuery;
use pob_session::views::skill_views::display::has_imbued_elsewhere;
use rubigo::{Button, Scrollbar, TextInput, TextInputEvent, Theme};

use super::{DialogClosed, close};
use crate::dialogs::form_helpers::dialog_modal_no_close;
use crate::session::SessionController;
use crate::tabs::skills::detail::GroupIdentity;
use crate::tabs::skills::detail::gem_icon::{FIELD_ICON_PX, gem_art_manifest, gem_icon};
use crate::tabs::skills::detail::gem_option::GemOptionRow;

const LIST_HEIGHT_PX: f32 = 306.0;

pub(super) struct ImbuedDialog {
    session: Entity<SessionController>,
    group: GroupIdentity,
    /// The supports that can be imbued.
    supports: Vec<GemOption>,
    /// The rows of the list: the supports that match the search.
    rows: Vec<usize>,
    /// The row that Enter picks.
    highlighted: Option<usize>,
    input: Entity<TextInput>,
    scroll: UniformListScrollHandle,
    _load: Task<()>,
    _subscription: Subscription,
}

impl EventEmitter<DialogClosed> for ImbuedDialog {}

impl ImbuedDialog {
    pub(super) fn new(
        session: Entity<SessionController>,
        group: GroupIdentity,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| TextInput::search(window, cx).placeholder("Search supports"));
        let subscription = cx.subscribe(&input, |this, _, event: &TextInputEvent, cx| {
            this.on_search_event(*event, cx);
        });
        let game = group.game;
        let query = session
            .read(cx)
            .query(move |session| session.list_gems(game), cx);
        let load = cx.spawn(async move |this, cx| {
            let gems = query.await.unwrap_or_default();
            let _ = this.update(cx, |dialog, cx| {
                dialog.supports = gems.into_iter().filter(|gem| gem.can_imbue).collect();
                dialog.filter(cx);
            });
        });
        Self {
            session,
            group,
            supports: Vec::new(),
            rows: Vec::new(),
            highlighted: None,
            input,
            scroll: UniformListScrollHandle::new(),
            _load: load,
            _subscription: subscription,
        }
    }

    /// Why the group cannot have an imbued support.
    fn blocked(&self, cx: &App) -> Option<&'static str> {
        let build = self.session.read(cx).build()?;
        let index = self.group.group_index;
        if build.skills.get(index)?.slot.is_none() {
            Some("Choose which item this skill is socketed in first.")
        } else if has_imbued_elsewhere(&build.skills, index) {
            Some(
                "Another skill in this item already has an imbued support. Each item can only \
                  have one.",
            )
        } else {
            None
        }
    }

    fn current(&self, cx: &App) -> Option<String> {
        let group = self.group.read(self.session.read(cx))?;
        group.imbued_support.clone()
    }

    fn filter(&mut self, cx: &mut Context<Self>) {
        let text = self.input.read(cx).text().clone();
        let query = SearchQuery::parse(&text);
        self.rows = (0..self.supports.len())
            .filter(|&index| query.matches_text(&[&self.supports[index].name]))
            .collect();
        self.highlighted = (!text.trim().is_empty() && !self.rows.is_empty()).then_some(0);
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        cx.notify();
    }

    fn on_search_event(&mut self, event: TextInputEvent, cx: &mut Context<Self>) {
        match event {
            TextInputEvent::Change => self.filter(cx),
            TextInputEvent::Submit => {
                if let Some(row) = self.highlighted {
                    self.pick(row, cx);
                }
            }
            TextInputEvent::Cancel => close(self, cx),
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let step = match event.keystroke.key.as_str() {
            "down" => 1,
            "up" => -1,
            _ => return,
        };
        let Some(last) = self.rows.len().checked_sub(1) else {
            return;
        };
        cx.stop_propagation();
        let row = self
            .highlighted
            .map_or(0, |row| row.saturating_add_signed(step).min(last));
        self.highlighted = Some(row);
        self.scroll.scroll_to_item(row, ScrollStrategy::Nearest);
        cx.notify();
    }

    fn pick(&mut self, row: usize, cx: &mut Context<Self>) {
        let support = self.rows.get(row).map(|&index| &self.supports[index]);
        if let Some(name) = support.map(|gem| gem.name.clone()) {
            self.set_support(Some(name), cx);
        }
    }

    fn set_support(&mut self, name: Option<String>, cx: &mut Context<Self>) {
        if name != self.current(cx) && self.group.is_current_in(self.session.read(cx)) {
            let index = self.group.group_index;
            self.session.update(cx, |session, cx| {
                session.set_imbued_support(index, name, cx);
            });
        }
        close(self, cx);
    }

    fn render_list(&self, cx: &Context<Self>) -> Stateful<Div> {
        let list = uniform_list(
            "imbued-supports",
            self.rows.len(),
            cx.processor(|this, range: Range<usize>, window, cx| {
                let manifest = gem_art_manifest(&this.session, cx);
                let current = this.current(cx);
                range
                    .filter_map(|row| {
                        let gem = &this.supports[*this.rows.get(row)?];
                        let base_id = Some(gem.base_id.as_str());
                        let icon =
                            gem_icon(manifest.as_deref(), base_id, FIELD_ICON_PX, window, cx);
                        let chosen = current.as_ref() == Some(&gem.name);
                        Some(this.render_row(row, gem, icon, chosen, cx))
                    })
                    .collect()
            }),
        )
        .track_scroll(&self.scroll)
        .size_full();
        div()
            .id("imbued-support-list")
            .relative()
            .h(px(LIST_HEIGHT_PX))
            .role(Role::ListBox)
            .aria_label("Supports")
            .child(list)
            .child(
                Scrollbar::vertical("imbued-supports-scrollbar", &self.scroll)
                    .overlay()
                    .auto_hide(),
            )
    }

    fn render_row(
        &self,
        row: usize,
        gem: &GemOption,
        icon: Div,
        chosen: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let option = GemOptionRow {
            list: "imbued-option",
            row,
            highlighted: self.highlighted == Some(row),
            chosen,
        };
        option
            .render(gem, icon, Theme::get(cx))
            .on_mouse_move(cx.listener(move |this, _, _, cx| {
                if this.highlighted != Some(row) {
                    this.highlighted = Some(row);
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| this.pick(row, cx)),
            )
    }
}

impl Render for ImbuedDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let modal =
            dialog_modal_no_close("skills-imbued-dialog", "Imbued support", 420., close, cx);
        let blocked = self.blocked(cx);
        let content: AnyElement = match blocked {
            Some(reason) => div()
                .debug_selector(|| "skills-imbued-blocked".to_owned())
                .child(reason)
                .into_any_element(),
            None => div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .on_key_down(cx.listener(Self::on_key_down))
                .child(self.input.clone())
                .child(self.render_list(cx))
                .into_any_element(),
        };
        let remove = self.current(cx).is_some().then(|| {
            div()
                .debug_selector(|| "skills-imbued-remove".to_owned())
                .child(
                    Button::new("skills-imbued-remove", "Remove the support")
                        .danger()
                        .on_click(cx.listener(|this, _, _, cx| this.set_support(None, cx))),
                )
                .into_any_element()
        });
        let modal = if blocked.is_none() {
            modal.initial_focus(self.input.focus_handle(cx))
        } else {
            modal
        };
        modal.child(content).footer_children(remove).footer(
            Button::new("skills-imbued-cancel", "Cancel")
                .on_click(cx.listener(|this, _, _, cx| close(this, cx))),
        )
    }
}
