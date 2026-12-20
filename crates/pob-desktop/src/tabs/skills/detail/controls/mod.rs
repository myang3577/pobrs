//! Top controls of a selected skill group: Label, Socketed in / Weapon sets, Enabled, Full DPS,
//! granted Count, Item sockets + Optimize Sockets, Source note, and `PoE` 1 Imbued Support.

mod imbued;
mod render;

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    Bounds, Context, Entity, Focusable, Pixels, ScrollHandle, Subscription, Window, prelude::*,
};
use pob_build::{GroupGemStates, PatchField, SkillEditPreview, SkillGroupUpdate};
use pob_core::Game;
use pob_core::build_xml::SkillCount;
use pob_session::views::skill_views::SkillGroupView;
use pob_session::views::skill_views::count_input::{MAX_COUNT_INPUT, count_input};
use pob_session::views::skill_views::display::POE1_GROUP_SLOTS;
use rubigo::{
    NumberField, NumberFieldEvent, Select, SelectEntry, SelectEvent, TextInput, TextInputEvent,
};

use super::GroupIdentity;
use super::preview_trigger::PreviewTrigger;
use super::previews::{HoverDiffState, SharedGemCatalog};
use crate::session::{EditOutcome, SessionController};

const LABEL_MAX_CHARS: usize = 50;

/// Stateful group header controls for Rows 1..=5 of the Skills detail pane.
pub(crate) struct GroupHeaderControls {
    pub(super) session: Entity<SessionController>,
    pub(super) group_index: usize,
    pub(super) identity: Option<GroupIdentity>,
    pub(super) group: Option<SkillGroupView>,
    pub(super) slot_imbued_elsewhere: bool,
    pub(super) catalog: SharedGemCatalog,
    pub(super) states: Option<GroupGemStates>,
    pub(super) label_input: Entity<TextInput>,
    label_edit: Option<(GroupIdentity, Option<String>)>,
    pub(super) slot_select: Entity<Select>,
    slot_values: Vec<String>,
    pub(super) group_count_field: Entity<NumberField>,
    group_count_edit: Option<GroupIdentity>,
    pub(super) imbued_input: Entity<TextInput>,
    pub(super) imbued_edit: Option<(GroupIdentity, Option<String>)>,
    pub(super) imbued_open: bool,
    /// The suggestion that Up and Down highlight, which Enter picks.
    pub(super) imbued_highlight: Option<usize>,
    pub(super) imbued_scroll: ScrollHandle,
    pub(super) imbued_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub(super) enabled_hover: HoverDiffState,
    pub(super) enabled_trigger: PreviewTrigger<Self>,
    pub(super) suppress_input: bool,
    _subscriptions: Vec<Subscription>,
}

impl GroupHeaderControls {
    /// Creates header controls for the selected skill group.
    pub(crate) fn new(
        session: Entity<SessionController>,
        catalog: SharedGemCatalog,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let label_input = cx.new(|cx| TextInput::new(window, cx).placeholder("Label").compact());
        let label_focus = label_input.read(cx).focus_handle(cx);
        let slot_values: Vec<String> = POE1_GROUP_SLOTS
            .iter()
            .map(|&(val, _)| val.to_owned())
            .collect();
        let slot_entries: Vec<SelectEntry> = POE1_GROUP_SLOTS
            .iter()
            .map(|&(_, label)| SelectEntry::option(label))
            .collect();
        let slot_select = cx.new(|cx| {
            Select::new("skill-group-slot", slot_entries, cx)
                .aria_label("Socketed in:")
                .compact()
        });
        let group_count_field = cx.new(|cx| {
            NumberField::new(Some(1.0), window, cx)
                .range(0.0, MAX_COUNT_INPUT)
                .clearable()
                .compact(cx)
        });
        let group_count_input = group_count_field.read(cx).input().clone();
        let imbued_input = cx.new(|cx| TextInput::search(window, cx).compact());
        let imbued_focus = imbued_input.read(cx).focus_handle(cx);

        let subscriptions = vec![
            cx.subscribe(&label_input, |this, input, event: &TextInputEvent, cx| {
                this.on_label_event(&input, *event, cx);
            }),
            cx.on_blur(&label_focus, window, |this, _, cx| {
                this.commit_label(cx);
            }),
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
            cx.subscribe(&imbued_input, |this, input, event: &TextInputEvent, cx| {
                this.on_imbued_event(&input, *event, cx);
            }),
            cx.on_focus(&imbued_focus, window, |this, _, cx| {
                if !this.is_imbued_disabled() {
                    this.imbued_open = true;
                    cx.notify();
                }
            }),
            cx.on_blur(&imbued_focus, window, |this, _, cx| {
                if this.imbued_open {
                    this.imbued_open = false;
                    this.commit_imbued(cx);
                }
                cx.notify();
            }),
        ];

        Self {
            session,
            group_index: 0,
            identity: None,
            group: None,
            slot_imbued_elsewhere: false,
            catalog,
            states: None,
            label_input,
            label_edit: None,
            slot_select,
            slot_values,
            group_count_field,
            group_count_edit: None,
            imbued_input,
            imbued_edit: None,
            imbued_open: false,
            imbued_highlight: None,
            imbued_scroll: ScrollHandle::new(),
            imbued_bounds: Rc::new(Cell::new(Bounds::default())),
            enabled_hover: HoverDiffState::default(),
            enabled_trigger: PreviewTrigger::new(
                |controls: &mut Self| &mut controls.enabled_trigger,
                Self::on_hover_enabled,
                window,
                cx,
            ),
            suppress_input: false,
            _subscriptions: subscriptions,
        }
    }

    /// Commits pending label, count, and imbued-support edits to their bound group identity.
    pub(crate) fn flush_pending(&mut self, cx: &mut Context<Self>) {
        self.commit_label(cx);
        if self.group_count_edit.is_some()
            && !self.group_count_field.update(cx, NumberField::commit)
        {
            self.group_count_edit = None;
        }
        if self.imbued_open {
            self.imbued_open = false;
            self.commit_imbued(cx);
        }
    }

    /// Discards pending edits without committing them.
    pub(crate) fn discard_pending(&mut self) {
        self.label_edit = None;
        self.group_count_edit = None;
        self.imbued_edit = None;
        self.imbued_open = false;
    }

    /// Synchronizes header fields from the selected socket group.
    pub(crate) fn sync(
        &mut self,
        group_index: usize,
        group: &SkillGroupView,
        slot_imbued_elsewhere: bool,
        states: Option<GroupGemStates>,
        catalog: SharedGemCatalog,
        cx: &mut Context<Self>,
    ) {
        let next_id = GroupIdentity::from_session(self.session.read(cx), group_index);
        let group_changed = self.identity != next_id;
        let data_changed = self.group.as_ref() != Some(group);
        self.group_index = group_index;
        self.identity = next_id;
        self.slot_imbued_elsewhere = slot_imbued_elsewhere;
        self.states = states;
        self.catalog = catalog;

        if group_changed || data_changed {
            self.group = Some(group.clone());
            self.enabled_hover.clear_cached();
            self.sync_inputs(group, group_changed, cx);
        }
        cx.notify();
    }

    pub(super) fn sync_inputs(
        &mut self,
        group: &SkillGroupView,
        reset_all: bool,
        cx: &mut Context<Self>,
    ) {
        self.suppress_input = true;
        if reset_all || self.label_edit.is_none() {
            let label = group.label.clone().unwrap_or_default();
            self.label_input.update(cx, |input, cx| {
                if reset_all || input.text().as_ref() != label {
                    input.set_text(label, cx);
                }
            });
        }
        self.sync_slot_select(group, cx);
        if reset_all || self.group_count_edit.is_none() {
            let count_val = Some(group.group_count.unwrap_or(SkillCount::ONE).get());
            self.group_count_field.update(cx, |f, cx| {
                if reset_all || f.value() != count_val {
                    f.set_value(count_val, cx);
                }
            });
        }
        self.sync_imbued_input(group, reset_all, cx);
        self.suppress_input = false;
    }

    fn sync_slot_select(&mut self, group: &SkillGroupView, cx: &mut Context<Self>) {
        let current_slot = group.slot.as_deref().unwrap_or("");
        let mut values: Vec<String> = POE1_GROUP_SLOTS
            .iter()
            .map(|&(val, _)| val.to_owned())
            .collect();
        let mut entries: Vec<SelectEntry> = POE1_GROUP_SLOTS
            .iter()
            .map(|&(_, label)| SelectEntry::option(label))
            .collect();
        if !current_slot.is_empty() && !values.iter().any(|v| v == current_slot) {
            values.push(current_slot.to_owned());
            entries.push(SelectEntry::option(current_slot.to_owned()));
        }
        let selected_slot = values.iter().position(|v| v == current_slot).unwrap_or(0);
        if self.slot_values != values {
            self.slot_values = values;
            self.slot_select
                .update(cx, |s, cx| s.set_entries(entries, cx));
        }
        let slot_disabled = group.source.is_some();
        self.slot_select.update(cx, |s, cx| {
            s.set_selected(Some(selected_slot), cx);
            s.set_disabled(slot_disabled, cx);
        });
    }

    fn sync_imbued_input(
        &mut self,
        group: &SkillGroupView,
        reset_all: bool,
        cx: &mut Context<Self>,
    ) {
        let imbued_disabled = self.is_imbued_disabled();
        if reset_all {
            self.imbued_open = false;
        }
        let should_sync_text = reset_all || (!self.imbued_open && self.imbued_edit.is_none());
        let imbued_text = group.imbued_support.clone().unwrap_or_default();
        self.imbued_input.update(cx, |input, cx| {
            if should_sync_text && (reset_all || input.text().as_ref() != imbued_text) {
                input.set_text(imbued_text, cx);
            }
            input.set_disabled(imbued_disabled, cx);
        });
    }

    pub(super) fn is_imbued_disabled(&self) -> bool {
        self.group
            .as_ref()
            .is_none_or(|g| g.slot.is_none() || g.source.is_some())
            || self.slot_imbued_elsewhere
    }

    fn on_label_event(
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
                if self.label_edit.is_none()
                    && let Some(id) = self.identity
                {
                    let original = self.group.as_ref().and_then(|g| g.label.clone());
                    self.label_edit = Some((id, original));
                }
                let text = input.read(cx).text().to_string();
                if text.chars().count() > LABEL_MAX_CHARS {
                    let clamped: String = text.chars().take(LABEL_MAX_CHARS).collect();
                    self.suppress_input = true;
                    input.update(cx, |f, cx| f.set_text(clamped, cx));
                    self.suppress_input = false;
                }
            }
            TextInputEvent::Submit => self.commit_label(cx),
            TextInputEvent::Cancel => {
                self.label_edit = None;
                if let Some(group) = self.group.clone() {
                    self.sync_inputs(&group, true, cx);
                }
            }
        }
    }

    fn commit_label(&mut self, cx: &mut Context<Self>) {
        let Some((target, original)) = self.label_edit.take() else {
            return;
        };
        if !target.is_current_in(self.session.read(cx)) {
            return;
        }
        let trimmed = self.label_input.read(cx).text().trim().to_owned();
        let next = (!trimmed.is_empty()).then_some(trimmed);
        if original == next {
            return;
        }
        let gi = target.group_index;
        let patch = SkillGroupUpdate {
            label: next.map_or(PatchField::Clear, PatchField::Set),
            ..SkillGroupUpdate::default()
        };
        let entity = cx.entity().downgrade();
        self.session.update(cx, |session, cx| {
            session.update_skill_group_then(
                gi,
                patch,
                move |outcome, _, cx| {
                    if outcome != EditOutcome::Applied {
                        cx.defer(move |cx| {
                            let _ = entity.update(cx, |this, cx| {
                                if let Some(group) = this.group.clone() {
                                    this.sync_inputs(&group, true, cx);
                                }
                            });
                        });
                    }
                },
                cx,
            );
        });
    }

    fn on_slot_change(&self, event: SelectEvent, cx: &mut Context<Self>) {
        let SelectEvent::Change(idx) = event else {
            return;
        };
        let Some(slot) = self.slot_values.get(idx) else {
            return;
        };
        let next = (!slot.is_empty()).then(|| slot.clone());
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
        if self.suppress_input {
            return;
        }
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

    pub(super) fn on_hover_enabled(&mut self, hovered: bool, cx: &mut Context<Self>) {
        let should_query = self.session.read(cx).active_game() == Game::Poe2;
        let edit = SkillEditPreview::ToggleGroup {
            group_index: self.group_index,
        };
        HoverDiffState::set_hovered(
            self,
            hovered,
            should_query,
            edit,
            |ctrl| &mut ctrl.enabled_hover,
            |ctrl| &ctrl.session,
            cx,
        );
    }
}
