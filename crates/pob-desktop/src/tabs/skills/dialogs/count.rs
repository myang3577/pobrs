//! The dialog that sets the count of a gem, or of a socket group that an item grants.

use gpui::{
    Context, Entity, EventEmitter, IntoElement, ParentElement, Render, Styled, Window, div,
};
use gpui::{Focusable, Subscription, prelude::*, px};
use pob_build::{GemUpdate, PatchField, SkillGroupUpdate};
use pob_core::build_xml::SkillCount;
use pob_session::views::skill_views::count_input::{MAX_COUNT_INPUT, count_input};
use pob_session::views::skill_views::display::GEM_COUNT_HELP;
use rubigo::{Button, NumberField, TextInput, TextInputEvent, Theme};

use super::{DialogClosed, close};
use crate::dialogs::form_helpers::{dialog_modal_no_close, labeled_field};
use crate::session::SessionController;
use crate::tabs::skills::detail::GroupIdentity;

pub(super) struct CountDialog {
    session: Entity<SessionController>,
    group: GroupIdentity,
    /// The gem, or nothing for the group.
    gem_index: Option<usize>,
    /// What the dialog counts.
    name: String,
    original: SkillCount,
    field: Entity<NumberField>,
    _subscription: Subscription,
}

impl EventEmitter<DialogClosed> for CountDialog {}

impl CountDialog {
    pub(super) fn new(
        session: Entity<SessionController>,
        group: GroupIdentity,
        gem_index: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let view = group.read(session.read(cx));
        let gem = gem_index.and_then(|index| view?.gems.get(index));
        let name = gem
            .map(|gem| gem.name_spec.clone())
            .or_else(|| view.map(|group| group.display_label.clone()))
            .unwrap_or_default();
        let original = gem
            .map(|gem| gem.count)
            .or_else(|| view?.group_count)
            .unwrap_or(SkillCount::ONE);
        let field = cx.new(|cx| {
            NumberField::new(Some(original.get()), window, cx)
                .range(0.0, MAX_COUNT_INPUT)
                .aria_label("Count", cx)
        });
        let input = field.read(cx).input().clone();
        input.update(cx, TextInput::select_all_text);
        let subscription = cx.subscribe(&input, |this, _, event: &TextInputEvent, cx| {
            if *event == TextInputEvent::Submit {
                this.save(cx);
            }
        });
        Self {
            session,
            group,
            gem_index,
            name,
            original,
            field,
            _subscription: subscription,
        }
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        self.field.update(cx, NumberField::commit);
        if self.field.read(cx).input().read(cx).is_invalid() {
            return;
        }
        let session = self.session.read(cx);
        let count = self
            .field
            .read(cx)
            .value()
            .map(|value| count_input(session.active_game(), value));
        if let Some(count) = count.filter(|&count| count != self.original)
            && self.group.is_current_in(session)
        {
            let group_index = self.group.group_index;
            let gem_index = self.gem_index;
            self.session.update(cx, |session, cx| {
                if let Some(gem_index) = gem_index {
                    let patch = GemUpdate {
                        count: Some(count),
                        ..GemUpdate::default()
                    };
                    session.update_gem(group_index, gem_index, patch, cx);
                } else {
                    let patch = SkillGroupUpdate {
                        group_count: PatchField::Set(count),
                        ..SkillGroupUpdate::default()
                    };
                    session.update_skill_group(group_index, patch, cx);
                }
            });
        }
        close(self, cx);
    }
}

impl Render for CountDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let title = format!("Count of {}", self.name);
        dialog_modal_no_close("skills-count-dialog", title, 420., close, cx)
            .initial_focus(self.field.focus_handle(cx))
            .child(labeled_field(
                "Count",
                div().w(px(96.)).child(self.field.clone()),
                cx,
            ))
            .child(
                div()
                    .text_size(theme.text.small)
                    .text_color(theme.colors.text_muted)
                    .child(GEM_COUNT_HELP),
            )
            .footer(
                Button::new("skills-count-save", "Save")
                    .primary()
                    .on_click(cx.listener(|this, _, _, cx| this.save(cx))),
            )
            .footer(
                Button::new("skills-count-cancel", "Cancel")
                    .on_click(cx.listener(|this, _, _, cx| close(this, cx))),
            )
    }
}
