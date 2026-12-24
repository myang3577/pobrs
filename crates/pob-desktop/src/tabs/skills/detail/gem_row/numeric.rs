//! Numeric field edit-binding and flushing for [`super::GemRowControls`].

use std::ops::RangeInclusive;

use gpui::{Context, Entity, Window, prelude::*};
use pob_build::GemUpdate;
use pob_core::Game;
use pob_session::views::skill_views::GemView;
use pob_session::views::skill_views::count_input::count_input;
use rubigo::{NumberField, NumberFieldEvent, TextInputEvent};

use super::GemRowControls;
use crate::tabs::skills::detail::GroupIdentity;

/// Identity and original value captured when the user starts editing a gem numeric field.
#[derive(Debug, Clone, Copy)]
pub(super) struct NumericEdit {
    group: GroupIdentity,
    gem_index: usize,
    original: Option<f64>,
}

/// Static descriptor binding one gem numeric field to its edit slot and update patch.
pub(super) struct NumericFieldSpec {
    slot: fn(&mut GemRowControls) -> &mut Option<NumericEdit>,
    current: fn(&GemView) -> Option<f64>,
    /// The stored value and the update for a committed value in a game.
    build_patch: fn(Game, f64) -> (f64, GemUpdate),
}

pub(super) const LEVEL_SPEC: NumericFieldSpec = NumericFieldSpec {
    slot: |row| &mut row.level_edit,
    current: |gem| gem.level.map(f64::from),
    build_patch: |_, val| {
        let level = clamp_u32(val, 1, 40);
        let patch = GemUpdate {
            level: Some(level),
            ..GemUpdate::default()
        };
        (f64::from(level), patch)
    },
};

pub(super) const QUALITY_SPEC: NumericFieldSpec = NumericFieldSpec {
    slot: |row| &mut row.quality_edit,
    current: |gem| gem.quality.map(f64::from),
    build_patch: |_, val| {
        let quality = clamp_u32(val, 0, 100);
        let patch = GemUpdate {
            quality: Some(quality),
            ..GemUpdate::default()
        };
        (f64::from(quality), patch)
    },
};

pub(super) const COUNT_SPEC: NumericFieldSpec = NumericFieldSpec {
    slot: |row| &mut row.count_edit,
    current: |gem| Some(gem.count.get()),
    build_patch: |game, val| {
        let count = count_input(game, val);
        let patch = GemUpdate {
            count: Some(count),
            ..GemUpdate::default()
        };
        (count.get(), patch)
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
        field: &Entity<NumberField>,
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
        let session = self.session.read(cx);
        if !edit.group.is_current_in(session) {
            return;
        }
        let (next, patch) = (spec.build_patch)(session.active_game(), val);
        // A `PoE` 1 count field shows the whole number that it stores.
        field.update(cx, |field, cx| field.set_value(Some(next), cx));
        if edit.original == Some(next) {
            return;
        }
        let (gi, idx) = (edit.group.group_index, edit.gem_index);
        self.session.update(cx, |session, cx| {
            session.update_gem(gi, idx, patch, cx);
        });
    }
}

/// A gem number field. A field that is not `whole` also takes a fraction. The Up and
/// Down keys step a focused field.
pub(super) fn number_field(
    label: &'static str,
    range: RangeInclusive<f64>,
    whole: bool,
    window: &mut Window,
    cx: &mut Context<GemRowControls>,
) -> Entity<NumberField> {
    cx.new(|cx| {
        let field = NumberField::new(None, window, cx);
        let field = if whole { field.integer() } else { field };
        field
            .range(*range.start(), *range.end())
            .aria_label(label, cx)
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
