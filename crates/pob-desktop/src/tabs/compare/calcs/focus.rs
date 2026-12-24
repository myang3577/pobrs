//! The keyboard focus of the Calcs view: a focused row label or buff and curse line shows its
//! breakdown as a hover does.

use gpui::{Context, Window};
use pob_session::views::compare::calcs::CompareCalcSection;

use super::CompareCalcs;
use super::side::Side;
use crate::widgets::input::focus_within::BoundsCell;

/// An element whose focus shows a breakdown.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) enum FocusKey {
    /// A row: its label and the cell of its breakdown.
    Row { label: String, cell: String },
    /// A buff or curse line of a build: its side and the cell of its breakdown.
    Effect { side: Side, cell: &'static str },
}

impl FocusKey {
    /// The key of a row, if it has a breakdown.
    pub(super) fn row(label: &str, cell: Option<&str>) -> Option<Self> {
        Some(Self::Row {
            label: label.to_owned(),
            cell: cell?.to_owned(),
        })
    }
}

impl CompareCalcs {
    /// Keeps a focus target for each row and line of `sections` with a breakdown.
    pub(super) fn sync_focus(
        &mut self,
        sections: &[CompareCalcSection],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rows = sections
            .iter()
            .flat_map(|section| &section.sub_sections)
            .flat_map(|sub| &sub.rows)
            .filter_map(|row| FocusKey::row(&row.label, row.cell_id.as_deref()));
        let effects = self.effect_lines(cx).into_iter().flat_map(|(line, texts)| {
            Side::BOTH
                .into_iter()
                .zip(texts)
                .filter_map(move |(side, text)| {
                    let cell = line.breakdown.filter(|_| text.is_some())?;
                    Some(FocusKey::Effect { side, cell })
                })
        });
        let keys: Vec<FocusKey> = rows.chain(effects).collect();
        self.focus.sync(keys, window, cx, Self::focus_changed);
    }

    /// The focus handle of the label of `row`.
    #[cfg(test)]
    pub(in crate::tabs::compare) fn row_focus(
        &self,
        row: &pob_session::views::compare::calcs::CompareCalcRow,
    ) -> Option<gpui::FocusHandle> {
        let row = FocusKey::row(&row.label, row.cell_id.as_deref());
        self.focus.handle(|key| Some(key) == row.as_ref())
    }

    fn focus_changed(
        &mut self,
        key: &FocusKey,
        focused: bool,
        bounds: &BoundsCell,
        cx: &mut Context<Self>,
    ) {
        match key {
            FocusKey::Row { label, cell } => {
                let row = self
                    .sections(cx)
                    .into_iter()
                    .flat_map(|section| section.sub_sections)
                    .flat_map(|sub| sub.rows)
                    .find(|row| row.label == *label && row.cell_id.as_ref() == Some(cell));
                if let Some(row) = row {
                    self.hover_row(&row, focused, cx);
                }
            }
            FocusKey::Effect { side, cell } => {
                self.effects(*side).update(cx, |popup, cx| {
                    popup.on_hover(cell, focused, bounds.get(), None, cx);
                });
            }
        }
    }
}
