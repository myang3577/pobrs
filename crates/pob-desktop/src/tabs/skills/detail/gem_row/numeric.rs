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
    original: Option<f64>,
}

/// A numeric field of a gem row, with its edit slot and its update patch.
pub(super) struct NumericFieldSpec {
    field: fn(&GemRowControls) -> &Entity<NumberField>,
    slot: fn(&mut GemRowControls) -> &mut Option<NumericEdit>,
    current: fn(&GemView) -> Option<f64>,
    /// The stored value and the update for a committed value in a game.
    build_patch: fn(Game, f64) -> (f64, GemUpdate),
}

/// The level, the quality, and the count.
pub(super) static NUMERIC_FIELDS: [NumericFieldSpec; 3] = [
    NumericFieldSpec {
        field: |row| &row.level_field,
        slot: |row| &mut row.level_edit,
        current: |gem| gem.level.map(f64::from),
        build_patch: |_, level| {
            let patch = GemUpdate {
                level: Some(whole_number(level)),
                ..GemUpdate::default()
            };
            (level, patch)
        },
    },
    NumericFieldSpec {
        field: |row| &row.quality_field,
        slot: |row| &mut row.quality_edit,
        current: |gem| gem.quality.map(f64::from),
        build_patch: |_, quality| {
            let patch = GemUpdate {
                quality: Some(whole_number(quality)),
                ..GemUpdate::default()
            };
            (quality, patch)
        },
    },
    NumericFieldSpec {
        field: |row| &row.count_field,
        slot: |row| &mut row.count_edit,
        current: |gem| Some(gem.count.get()),
        build_patch: |game, value| {
            let count = count_input(game, value);
            let patch = GemUpdate {
                count: Some(count),
                ..GemUpdate::default()
            };
            (count.get(), patch)
        },
    },
];

impl GemRowControls {
    /// Commits any pending numeric edits on this row against their bound gem identity.
    pub(crate) fn flush_pending(&mut self, cx: &mut Context<Self>) {
        for spec in &NUMERIC_FIELDS {
            let field = (spec.field)(self).clone();
            if (spec.slot)(self).is_some() && !field.update(cx, NumberField::commit) {
                *(spec.slot)(self) = None;
            }
        }
    }

    /// Discards pending numeric edits without committing them.
    pub(crate) fn discard_pending(&mut self) {
        for spec in &NUMERIC_FIELDS {
            *(spec.slot)(self) = None;
        }
    }

    /// Shows the numbers of `gem` in the fields that the user does not edit, or in all of them.
    pub(super) fn sync_numeric_fields(
        &mut self,
        gem: Option<&GemView>,
        disabled: bool,
        reset_all: bool,
        cx: &mut Context<Self>,
    ) {
        for spec in &NUMERIC_FIELDS {
            if !reset_all && (spec.slot)(self).is_some() {
                continue;
            }
            let value = gem.and_then(spec.current);
            (spec.field)(self).update(cx, |field, cx| {
                if reset_all || field.value() != value {
                    field.set_value(value, cx);
                }
                field.set_disabled(disabled, cx);
            });
        }
    }

    fn start_edit(&self, spec: &NumericFieldSpec) -> Option<NumericEdit> {
        Some(NumericEdit {
            group: self.identity?,
            original: (spec.current)(self.gem.as_ref()?),
        })
    }

    pub(super) fn on_numeric_input(&mut self, event: TextInputEvent, spec: &NumericFieldSpec) {
        match event {
            TextInputEvent::Change => {
                if (spec.slot)(self).is_none() {
                    *(spec.slot)(self) = self.start_edit(spec);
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
        let edit = (spec.slot)(self).take();
        let Some(edit) = edit.or_else(|| self.start_edit(spec)) else {
            return;
        };
        let session = self.session.read(cx);
        if !edit.group.is_current_in(session) {
            return;
        }
        let (next, patch) = (spec.build_patch)(session.active_game(), val);
        // A `PoE` 1 count field shows the whole number that it stores.
        (spec.field)(self).update(cx, |field, cx| field.set_value(Some(next), cx));
        if edit.original == Some(next) {
            return;
        }
        let (gi, idx) = (edit.group.group_index, self.gem_index);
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

/// The value of a field that rounds it and clamps it to a range without negative numbers.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "The field commits non-negative whole numbers."
)]
const fn whole_number(value: f64) -> u32 {
    value as u32
}
