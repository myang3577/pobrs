//! The stats of the Calcs tab for the quick switcher, and going to one of them: the tab expands
//! its sub-section, scrolls it into view, and outlines it for a moment, because the grid is large.

use std::time::Duration;

use gpui::{App, Bounds, Context, Pixels, Point, Task, point, px};
use pob_build::CalcRowView;

use super::CalcsTab;
use crate::dialogs::quick_switcher::{CalcStat, StatEntry};

/// How long the stat that the switcher went to stays outlined.
const FLASH_TIME: Duration = Duration::from_millis(1600);
/// Most paints that scroll to the stat while the cards take their measured heights.
const SCROLL_TRIES: u8 = 8;
/// Space at the left of a stat that the grid scrolls to.
const SCROLL_MARGIN: f32 = 8.;

/// The stat that the switcher went to, while it is outlined.
pub(super) struct StatFlash {
    pub(super) stat: CalcStat,
    /// The scroll to the stat, until it is in place. A popped-out section needs none.
    scroll: Option<ScrollToStat>,
    _clear: Task<()>,
}

#[derive(Default)]
struct ScrollToStat {
    tries: u8,
    /// The place of the stat in the grid at the last paint.
    last: Option<Point<Pixels>>,
}

/// The text of the values of `row`, by column.
fn value_text(row: &CalcRowView) -> String {
    row.cells
        .iter()
        .map(|cell| {
            cell.text
                .iter()
                .map(|span| span.text.as_str())
                .collect::<String>()
        })
        .filter(|text| !text.trim().is_empty())
        .collect::<Vec<_>>()
        .join(" / ")
}

/// Whether `a` and `b` are less than half a pixel apart on each axis.
fn near(a: Point<Pixels>, b: Point<Pixels>) -> bool {
    (a.x - b.x).abs() < px(0.5) && (a.y - b.y).abs() < px(0.5)
}

/// The number of rows before `index` in `rows` with the label of row `index`. Some sections show
/// two rows with one label, such as "Average Damage".
pub(super) fn occurrence(rows: &[CalcRowView], index: usize) -> usize {
    let label = rows.get(index).and_then(|row| row.label.as_ref());
    rows.iter()
        .take(index)
        .filter(|row| row.label.as_ref() == label)
        .count()
}

impl CalcsTab {
    /// The labelled rows of the sections that the tab calculated, in section order. Rows of
    /// collapsed sub-sections are included.
    #[must_use]
    pub fn stat_entries(&self, cx: &App) -> Vec<StatEntry> {
        let Some(build) = self.session.read(cx).build() else {
            return Vec::new();
        };
        let inspected = self.inspection.inspected(self.query.as_ref(), build);
        let mut entries = Vec::new();
        for section in inspected.sections {
            for sub in &section.sub_sections {
                for (index, row) in sub.rows.iter().enumerate() {
                    let Some(label) = row.label.as_ref().filter(|label| !label.is_empty()) else {
                        continue;
                    };
                    entries.push(StatEntry {
                        stat: CalcStat {
                            section: section.id.clone(),
                            sub_section: sub.id.clone(),
                            label: label.clone(),
                            occurrence: occurrence(&sub.rows, index),
                        },
                        heading: sub.label.clone(),
                        value: value_text(row),
                    });
                }
            }
        }
        entries
    }

    /// Shows `stat`: expands its sub-section and the first one of its card (which hides the whole
    /// card), scrolls the grid to it, and outlines it for [`FLASH_TIME`].
    pub fn show_stat(&mut self, stat: CalcStat, cx: &mut Context<Self>) {
        let collapsed: Vec<String> = self
            .session
            .read(cx)
            .build()
            .and_then(|build| {
                let inspected = self.inspection.inspected(self.query.as_ref(), build);
                let section = inspected.sections.iter().find(|s| s.id == stat.section)?;
                let overrides = self.overlays.read(cx).collapse();
                let first = section.sub_sections.first();
                let target = section
                    .sub_sections
                    .iter()
                    .find(|s| s.id == stat.sub_section);
                Some(
                    first
                        .into_iter()
                        .chain(target.filter(|target| {
                            Some(target.id.as_str()) != first.map(|f| f.id.as_str())
                        }))
                        .filter(|sub| {
                            overrides
                                .get(&(section.id.clone(), sub.id.clone()))
                                .copied()
                                .unwrap_or(sub.collapsed)
                        })
                        .map(|sub| sub.id.clone())
                        .collect(),
                )
            })
            .unwrap_or_default();
        self.overlays.update(cx, |overlays, cx| {
            for sub in collapsed {
                overlays.set_collapsed(&stat.section, &sub, false, cx);
            }
        });
        let popped_out = self.overlays.read(cx).popped_out().contains(&stat.section);
        let clear = cx.spawn(async move |tab, cx| {
            cx.background_executor().timer(FLASH_TIME).await;
            let _ = tab.update(cx, |tab, cx| {
                tab.flash = None;
                cx.notify();
            });
        });
        self.flash = Some(StatFlash {
            stat,
            scroll: (!popped_out).then(ScrollToStat::default),
            _clear: clear,
        });
        cx.notify();
    }

    /// The outlined stat, if any.
    #[must_use]
    pub fn flashed_stat(&self) -> Option<&CalcStat> {
        self.flash.as_ref().map(|flash| &flash.stat)
    }

    /// Whether the grid still scrolls to the outlined stat.
    pub(super) fn scrolls_to_stat(&self) -> bool {
        self.flash
            .as_ref()
            .is_some_and(|flash| flash.scroll.is_some())
    }

    /// Scrolls the grid so that the outlined stat, painted at `row`, is in the middle. The layout
    /// of the cards can move it in the next paints, so the scroll ends when it stays in place.
    pub(super) fn scroll_to_stat(&mut self, row: Bounds<Pixels>, cx: &mut Context<Self>) {
        let Some(flash) = self.flash.as_mut() else {
            return;
        };
        let Some(scroll) = flash.scroll.as_mut() else {
            return;
        };
        let viewport = self.scroll.bounds();
        let offset = self.scroll.offset();
        let max = self.scroll.max_offset();
        let place = row.origin - viewport.origin - offset;
        let visible_x = place.x + offset.x >= px(0.)
            && place.x + row.size.width + offset.x <= viewport.size.width;
        let x = if visible_x {
            offset.x
        } else {
            px(SCROLL_MARGIN) - place.x
        };
        let y = (viewport.size.height - row.size.height) / 2. - place.y;
        let next = point(x.min(px(0.)).max(-max.x), y.min(px(0.)).max(-max.y));
        let moved = !near(next, offset);
        let settled = !moved && scroll.last.is_some_and(|last| near(last, place));
        scroll.last = Some(place);
        scroll.tries += 1;
        if settled || scroll.tries >= SCROLL_TRIES {
            flash.scroll = None;
            return;
        }
        if moved {
            self.scroll.set_offset(next);
        }
        // This runs in a paint, where a notify draws no new frame: notify after the paint.
        cx.spawn(async move |tab, cx| tab.update(cx, |_, cx| cx.notify()))
            .detach();
    }
}

#[cfg(test)]
mod tests {
    use pob_build::CalcRowView;

    use super::occurrence;

    fn row(label: Option<&str>) -> CalcRowView {
        CalcRowView {
            label: label.map(str::to_owned),
            color: None,
            cells: Vec::new(),
        }
    }

    #[test]
    fn a_repeated_label_counts_the_rows_before_it() {
        let rows = [
            row(Some("Average Damage")),
            row(None),
            row(Some("Total")),
            row(Some("Average Damage")),
        ];
        assert_eq!(occurrence(&rows, 0), 0);
        assert_eq!(occurrence(&rows, 2), 0);
        assert_eq!(occurrence(&rows, 3), 1);
    }
}
