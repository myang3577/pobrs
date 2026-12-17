//! Event subscriptions for the sidebar main-skill selectors and numeric fields.

use gpui::{Context, Entity, Subscription};
use pob_app::{PatchField, SkillChoicesUpdate, SkillGroupUpdate};
use rubigo::{NumberField, NumberFieldEvent, Select, SelectEvent};

use super::{MAX_COUNT, MainSkillControls, main_group_index_of};

pub(super) struct SkillControlRefs<'a> {
    pub(super) group: &'a Entity<Select>,
    pub(super) active_skill: &'a Entity<Select>,
    pub(super) stat_set: &'a Entity<Select>,
    pub(super) part: &'a Entity<Select>,
    pub(super) stages: &'a Entity<NumberField>,
    pub(super) mines: &'a Entity<NumberField>,
    pub(super) minion: &'a Entity<Select>,
    pub(super) minion_skill: &'a Entity<Select>,
    pub(super) minion_stat_set: &'a Entity<Select>,
}

pub(super) fn subscribe_all<V: 'static>(
    refs: &SkillControlRefs<'_>,
    cx: &mut Context<V>,
    get: fn(&mut V) -> &mut MainSkillControls,
) -> Vec<Subscription> {
    vec![
        cx.subscribe(refs.group, move |view, _, event, cx| {
            if let SelectEvent::Change(index) = *event {
                let controls = get(view);
                if controls.group_count > 0 {
                    let group = u32::try_from(index + 1).unwrap_or(1);
                    controls
                        .store
                        .update(cx, |s, cx| s.set_main_socket_group(group, cx));
                }
            }
        }),
        cx.subscribe(refs.active_skill, move |view, _, event, cx| {
            if let SelectEvent::Change(index) = *event {
                let controls = get(view);
                if let Some(group_index) = main_group_index_of(controls.store.read(cx).build()) {
                    let active = u32::try_from(index + 1).unwrap_or(1);
                    let patch = SkillGroupUpdate {
                        main_active_skill: Some(active),
                        ..SkillGroupUpdate::default()
                    };
                    controls
                        .store
                        .update(cx, |s, cx| s.update_skill_group(group_index, patch, cx));
                }
            }
        }),
        subscribe_choice_select(refs.stat_set, cx, get, |val| SkillChoicesUpdate {
            stat_set: Some(val),
            ..SkillChoicesUpdate::default()
        }),
        subscribe_choice_select(refs.part, cx, get, |val| SkillChoicesUpdate {
            skill_part: Some(val),
            ..SkillChoicesUpdate::default()
        }),
        subscribe_count_field(refs.stages, cx, get, |stages| SkillChoicesUpdate {
            stages,
            ..SkillChoicesUpdate::default()
        }),
        subscribe_count_field(refs.mines, cx, get, |mines| SkillChoicesUpdate {
            mines,
            ..SkillChoicesUpdate::default()
        }),
        cx.subscribe(refs.minion, move |view, _, event, cx| {
            if let SelectEvent::Change(index) = *event {
                get(view).select_minion(index, cx);
            }
        }),
        subscribe_choice_select(refs.minion_skill, cx, get, |val| SkillChoicesUpdate {
            minion_skill: Some(val),
            ..SkillChoicesUpdate::default()
        }),
        subscribe_choice_select(refs.minion_stat_set, cx, get, |val| SkillChoicesUpdate {
            minion_stat_set: Some(val),
            ..SkillChoicesUpdate::default()
        }),
    ]
}

fn subscribe_choice_select<V: 'static>(
    select: &Entity<Select>,
    cx: &mut Context<V>,
    get: fn(&mut V) -> &mut MainSkillControls,
    build_update: fn(u32) -> SkillChoicesUpdate,
) -> Subscription {
    cx.subscribe(select, move |view, _, event, cx| {
        if let SelectEvent::Change(index) = *event {
            let one_based = u32::try_from(index + 1).unwrap_or(1);
            get(view).update_choices(build_update(one_based), cx);
        }
    })
}

fn subscribe_count_field<V: 'static>(
    field: &Entity<NumberField>,
    cx: &mut Context<V>,
    get: fn(&mut V) -> &mut MainSkillControls,
    build_update: fn(PatchField<u32>) -> SkillChoicesUpdate,
) -> Subscription {
    cx.subscribe(field, move |view, _, event, cx| {
        let NumberFieldEvent::Commit(value) = *event;
        get(view).update_choices(build_update(opt_u32_patch(value)), cx);
    })
}

fn opt_u32_patch(value: Option<f64>) -> PatchField<u32> {
    match value {
        None => PatchField::Clear,
        Some(v) => {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "Count field is integer-rounded and clamped to 0..=999."
            )]
            let n = v.round().clamp(0.0, MAX_COUNT) as u32;
            PatchField::Set(n)
        }
    }
}
