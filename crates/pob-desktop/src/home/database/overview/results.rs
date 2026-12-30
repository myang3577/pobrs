//! The results of a search of all categories, in the overview.

use gpui::{AnyElement, Context, IntoElement, Window, div, prelude::*, px};
use pob_format::localize_number;
use pob_session::database::EntryId;
use rubigo::{Button, Panel, Theme};

use super::{GAP_PX, category_icon, columns};
use crate::home::database::DatabasePage;
use crate::home::database::catalog::CategoryRows;
use crate::widgets::colors::tone_color;
use crate::widgets::form::muted;

/// The least width of the results of a category.
const RESULTS_MIN_PX: f32 = 320.;
/// The most results of a category.
const RESULTS_LIMIT: usize = 6;

impl DatabasePage {
    /// The categories with a match and the positions of their matches, the best match first.
    pub(in crate::home::database) fn results(&self) -> Vec<(&CategoryRows, &[usize])> {
        let mut results: Vec<_> = self
            .matches
            .iter()
            .filter_map(|(category, matches)| {
                let rows = self.shown.rows_of(*category)?;
                Some((matches.best?, rows, matches.rows.as_slice()))
            })
            .collect();
        results.sort_by_key(|(best, ..)| *best);
        results
            .into_iter()
            .map(|(_, rows, matches)| (rows, matches))
            .collect()
    }

    /// Opens the best result of the overview.
    pub(in crate::home::database) fn open_best_result(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.shown.place.category.is_some() {
            return;
        }
        let best = self.results().first().and_then(|(rows, matches)| {
            Some(EntryId {
                category: rows.category,
                key: rows.rows.get(*matches.first()?)?.entry.key.clone(),
            })
        });
        if let Some(id) = best {
            self.open_entry(id, window, cx);
        }
    }

    /// The best matches of each category, the category with the best match first.
    pub(in crate::home::database) fn render_results(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let results = self.results();
        if results.is_empty() {
            return muted("Nothing matches your search.", cx).into_any_element();
        }
        let count = columns(self.content_width(), RESULTS_MIN_PX, GAP_PX);
        let panels: Vec<AnyElement> = results
            .into_iter()
            .map(|(rows, matches)| {
                let category = rows.category;
                let (icon, tone) = category_icon(category);
                let entries: Vec<_> = matches
                    .iter()
                    .take(RESULTS_LIMIT)
                    .filter_map(|&index| rows.rows.get(index))
                    .enumerate()
                    .map(|(index, row)| {
                        let id = EntryId {
                            category,
                            key: row.entry.key.clone(),
                        };
                        let button = format!("database-result-{category:?}-{index}");
                        Self::render_entry_button(button, id, row, window, cx)
                    })
                    .collect();
                let total = localize_number(&matches.len().to_string());
                let accent = Theme::get(cx).colors.accent;
                let color = tone_color(Some(tone), accent);
                let mut panel = Panel::new(category.label()).icon(icon, color).min_w_0();
                if matches.len() > RESULTS_LIMIT {
                    panel = panel.action(
                        Button::new(
                            format!("database-results-{category:?}"),
                            format!("Show all {total}"),
                        )
                        .compact()
                        .on_click(cx.listener(
                            move |this, _, window, cx| {
                                this.choose_category(category, window, cx);
                            },
                        )),
                    );
                }
                panel
                    .child(div().flex().flex_col().children(entries))
                    .into_any_element()
            })
            .collect();
        div()
            .grid()
            .grid_cols(count)
            .gap(px(GAP_PX))
            .items_start()
            .children(panels)
            .into_any_element()
    }
}
