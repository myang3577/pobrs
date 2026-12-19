//! Numeric field edit-binding and flushing for [`super::GemRowControls`].

use gpui::{Context, Entity, Window, prelude::*};
use pob_build::GemUpdate;
use pob_session::views::skill_views::GemView;
use rubigo::{NumberField, NumberFieldEvent, TextInputEvent};

use super::GemRowControls;
use crate::tabs::skills::detail::GroupIdentity;

/// Identity and original value captured when the user starts editing a gem numeric field.
#[derive(Debug, Clone, Copy)]
pub(super) struct NumericEdit {
    group: GroupIdentity,
    gem_index: usize,
    original: Option<u32>,
}

/// Static descriptor binding one gem numeric field to its edit slot, bounds, and update patch.
pub(super) struct NumericFieldSpec {
    min: u32,
    max: u32,
    slot: fn(&mut GemRowControls) -> &mut Option<NumericEdit>,
    current: fn(&GemView) -> Option<u32>,
    build_patch: fn(u32) -> GemUpdate,
}

pub(super) const LEVEL_SPEC: NumericFieldSpec = NumericFieldSpec {
    min: 1,
    max: 40,
    slot: |row| &mut row.level_edit,
    current: |gem| gem.level,
    build_patch: |val| GemUpdate {
        level: Some(val),
        ..GemUpdate::default()
    },
};

pub(super) const QUALITY_SPEC: NumericFieldSpec = NumericFieldSpec {
    min: 0,
    max: 100,
    slot: |row| &mut row.quality_edit,
    current: |gem| gem.quality,
    build_patch: |val| GemUpdate {
        quality: Some(val),
        ..GemUpdate::default()
    },
};

pub(super) const COUNT_SPEC: NumericFieldSpec = NumericFieldSpec {
    min: 0,
    max: 999,
    slot: |row| &mut row.count_edit,
    current: |gem| Some(gem.count),
    build_patch: |val| GemUpdate {
        count: Some(val),
        ..GemUpdate::default()
    },
};

impl GemRowControls {
    /// Commits any pending numeric edits on this row against their bound gem identity.
    pub(crate) fn flush_pending(&mut self, cx: &mut Context<Self>) {
        if self.level_edit.is_some() && !self.level_field.update(cx, NumberField::commit) {
            self.level_edit = None;
        }
        if self.quality_edit.is_some() && !self.quality_field.update(cx, NumberField::commit) {
            self.quality_edit = None;
        }
        if self.count_edit.is_some() && !self.count_field.update(cx, NumberField::commit) {
            self.count_edit = None;
        }
    }

    /// Discards pending numeric edits without committing them.
    pub(crate) fn discard_pending(&mut self) {
        self.level_edit = None;
        self.quality_edit = None;
        self.count_edit = None;
    }

    pub(super) fn on_numeric_input(&mut self, event: TextInputEvent, spec: &NumericFieldSpec) {
        match event {
            TextInputEvent::Change => {
                if (spec.slot)(self).is_none()
                    && let (Some(group), Some(gem)) = (self.identity, self.gem.as_ref())
                {
                    *(spec.slot)(self) = Some(NumericEdit {
                        group,
                        gem_index: self.gem_index,
                        original: (spec.current)(gem),
                    });
                }
            }
            TextInputEvent::Cancel => *(spec.slot)(self) = None,
            TextInputEvent::Submit => {}
        }
    }

    pub(super) fn commit_numeric_field(
        &mut self,
        event: NumberFieldEvent,
        spec: &NumericFieldSpec,
        cx: &mut Context<Self>,
    ) {
        let NumberFieldEvent::Commit(Some(val)) = event else {
            *(spec.slot)(self) = None;
            return;
        };
        let edit = (spec.slot)(self).take().or_else(|| {
            let group = self.identity?;
            let gem = self.gem.as_ref()?;
            Some(NumericEdit {
                group,
                gem_index: self.gem_index,
                original: (spec.current)(gem),
            })
        });
        let Some(edit) = edit else {
            return;
        };
        if !edit.group.is_current_in(self.session.read(cx)) {
            return;
        }
        let next = clamp_u32(val, spec.min, spec.max);
        if edit.original == Some(next) {
            return;
        }
        let (gi, idx) = (edit.group.group_index, edit.gem_index);
        self.session.update(cx, |session, cx| {
            session.update_gem(gi, idx, (spec.build_patch)(next), cx);
        });
    }
}

pub(super) fn int_number_field(
    min: f64,
    max: f64,
    window: &mut Window,
    cx: &mut Context<GemRowControls>,
) -> Entity<NumberField> {
    cx.new(|cx| {
        NumberField::new(None, window, cx)
            .integer()
            .range(min, max)
            .step_buttons()
            .compact(cx)
    })
}

pub(super) fn sync_num_field(
    field: &Entity<NumberField>,
    value: Option<f64>,
    disabled: bool,
    force_reset: bool,
    cx: &mut Context<GemRowControls>,
) {
    field.update(cx, |f, cx| {
        if force_reset || f.value() != value {
            f.set_value(value, cx);
        }
        f.set_disabled(disabled, cx);
    });
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Clamped non-negative integer within min..=max."
)]
fn clamp_u32(val: f64, min: u32, max: u32) -> u32 {
    if !val.is_finite() {
        return min;
    }
    val.round().clamp(f64::from(min), f64::from(max)) as u32
}
