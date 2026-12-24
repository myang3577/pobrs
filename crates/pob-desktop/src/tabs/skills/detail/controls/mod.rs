//! The settings of the selected socket group: its item slot, switches, item sockets, and notes.

mod render;
mod slot_tooltip;

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{Context, Entity, Subscription, Window, prelude::*};
use pob_build::{GroupGemStates, PatchField, SkillEditPreview, SkillGroupUpdate};
use pob_core::Game;
use pob_core::build_xml::SkillCount;
use pob_session::views::skill_views::SkillGroupView;
use pob_session::views::skill_views::count_input::{MAX_COUNT_INPUT, count_input};
use pob_session::views::skill_views::display::POE1_GROUP_SLOTS;
use rubigo::{NumberField, NumberFieldEvent, Select, SelectEntry, SelectEvent, TextInputEvent};

use super::GroupIdentity;
use super::preview_trigger::PreviewTrigger;
use super::previews::TogglePreview;
use crate::session::SessionController;

/// The controls above the gems of the selected socket group.
pub(crate) struct GroupHeaderControls {
    pub(super) session: Entity<SessionController>,
    pub(super) group_index: usize,
    pub(super) identity: Option<GroupIdentity>,
    pub(super) group: Option<SkillGroupView>,
    pub(super) states: Option<GroupGemStates>,
    pub(super) slot_select: Entity<Select>,
    slot_values: Rc<RefCell<Vec<String>>>,
    pub(super) group_count_field: Entity<NumberField>,
    group_count_edit: Option<GroupIdentity>,
    pub(super) enabled_preview: TogglePreview<Self>,
    _subscriptions: Vec<Subscription>,
}

impl GroupHeaderControls {
    /// Creates header controls for the selected skill group.
    pub(crate) fn new(
        session: Entity<SessionController>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (slot_select, slot_values) = slot_tooltip::create_slot_select(&session, cx);
        let group_count_field = cx.new(|cx| {
            NumberField::new(Some(1.0), window, cx)
                .range(0.0, MAX_COUNT_INPUT)
                .clearable()
                .compact(cx)
        });
        let group_count_input = group_count_field.read(cx).input().clone();

        let subscriptions = vec![
            cx.subscribe(&slot_select, |this, _, event: &SelectEvent, cx| {
                this.on_slot_change(*event, cx);
            }),
            cx.subscribe(&group_count_input, |this, _, event: &TextInputEvent, _| {
                this.on_group_count_input(*event);
            }),
            cx.subscribe(
                &group_count_field,
                |this, _, event: &NumberFieldEvent, cx| {
                    this.on_group_count_commit(*event, cx);
                },
            ),
        ];

        Self {
            session,
            group_index: 0,
            identity: None,
            group: None,
            states: None,
            slot_select,
            slot_values,
            group_count_field,
            group_count_edit: None,
            enabled_preview: TogglePreview::new(PreviewTrigger::new(
                |controls: &mut Self| &mut controls.enabled_preview.trigger,
                Self::load_enabled_preview,
                window,
                cx,
            )),
            _subscriptions: subscriptions,
        }
    }

    /// Commits a pending count to its bound group identity.
    pub(crate) fn flush_pending(&mut self, cx: &mut Context<Self>) {
        if self.group_count_edit.is_some()
            && !self.group_count_field.update(cx, NumberField::commit)
        {
            self.group_count_edit = None;
        }
    }

    /// Discards pending edits without committing them.
    pub(crate) const fn discard_pending(&mut self) {
        self.group_count_edit = None;
    }

    /// Synchronizes header fields from the selected socket group.
    pub(crate) fn sync(
        &mut self,
        group_index: usize,
        group: &SkillGroupView,
        states: Option<GroupGemStates>,
        cx: &mut Context<Self>,
    ) {
        let next_id = GroupIdentity::from_session(self.session.read(cx), group_index);
        let group_changed = self.identity != next_id;
        let data_changed = self.group.as_ref() != Some(group);
        self.group_index = group_index;
        self.identity = next_id;
        self.states = states;

        if group_changed || data_changed {
            self.group = Some(group.clone());
            self.enabled_preview.clear_cached();
            self.sync_inputs(group, group_changed, cx);
        }
        cx.notify();
    }

    fn sync_inputs(&mut self, group: &SkillGroupView, reset_all: bool, cx: &mut Context<Self>) {
        self.sync_slot_select(group, cx);
        if reset_all || self.group_count_edit.is_none() {
            let count_val = Some(group.group_count.unwrap_or(SkillCount::ONE).get());
            self.group_count_field.update(cx, |f, cx| {
                if reset_all || f.value() != count_val {
                    f.set_value(count_val, cx);
                }
            });
        }
    }

    fn sync_slot_select(&self, group: &SkillGroupView, cx: &mut Context<Self>) {
        let current = group.slot.as_deref().unwrap_or("");
        let mut slots: Vec<(&str, &str)> = POE1_GROUP_SLOTS.to_vec();
        if !slots.iter().any(|&(value, _)| value == current) {
            slots.push((current, current));
        }
        let selected = slots.iter().position(|&(value, _)| value == current);
        let values: Vec<String> = slots.iter().map(|&(value, _)| value.to_owned()).collect();
        self.slot_select.update(cx, |select, cx| {
            if *self.slot_values.borrow() != values {
                *self.slot_values.borrow_mut() = values;
                let labels = slots.iter().map(|&(_, label)| label.to_owned());
                select.set_entries(labels.map(SelectEntry::option).collect(), cx);
            }
            select.set_selected(selected, cx);
            select.set_disabled(group.source.is_some(), cx);
        });
    }

    fn on_slot_change(&self, event: SelectEvent, cx: &mut Context<Self>) {
        let SelectEvent::Change(idx) = event else {
            return;
        };
        let Some(slot) = self.slot_values.borrow().get(idx).cloned() else {
            return;
        };
        let next = (!slot.is_empty()).then_some(slot);
        if self.group.as_ref().and_then(|g| g.slot.as_deref()) == next.as_deref() {
            return;
        }
        let gi = self.group_index;
        let patch = SkillGroupUpdate {
            slot: next.map_or(PatchField::Clear, PatchField::Set),
            ..SkillGroupUpdate::default()
        };
        self.session
            .update(cx, |session, cx| session.update_skill_group(gi, patch, cx));
    }

    fn on_group_count_input(&mut self, event: TextInputEvent) {
        match event {
            TextInputEvent::Change => {
                if self.group_count_edit.is_none() {
                    self.group_count_edit = self.identity;
                }
            }
            TextInputEvent::Cancel => self.group_count_edit = None,
            TextInputEvent::Submit => {}
        }
    }

    fn on_group_count_commit(&mut self, event: NumberFieldEvent, cx: &mut Context<Self>) {
        let NumberFieldEvent::Commit(val) = event;
        let Some(target) = self.group_count_edit.take().or(self.identity) else {
            return;
        };
        let session = self.session.read(cx);
        if !target.is_current_in(session) {
            return;
        }
        let patch_count = match val {
            Some(num) => {
                let count = count_input(session.active_game(), num);
                // A `PoE` 1 count field shows the whole number that it stores.
                self.group_count_field
                    .update(cx, |field, cx| field.set_value(Some(count.get()), cx));
                PatchField::Set(count)
            }
            None => PatchField::Clear,
        };
        let gi = target.group_index;
        self.session.update(cx, |session, cx| {
            session.update_skill_group(
                gi,
                SkillGroupUpdate {
                    group_count: patch_count,
                    ..SkillGroupUpdate::default()
                },
                cx,
            );
        });
    }

    fn load_enabled_preview(&mut self, shows: bool, cx: &mut Context<Self>) {
        let session = self.session.clone();
        let edit = (session.read(cx).active_game() == Game::Poe2).then_some(
            SkillEditPreview::ToggleGroup {
                group_index: self.group_index,
            },
        );
        TogglePreview::load(
            self,
            shows,
            edit,
            session,
            |this| &mut this.enabled_preview,
            cx,
        );
    }
}
