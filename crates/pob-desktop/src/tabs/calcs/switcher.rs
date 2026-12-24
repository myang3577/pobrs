//! The stats of the Calcs tab for the quick switcher, and going to one of them or to the cell that
//! explains a stat of the sidebar: the tab shows its subject, expands its sub-section, scrolls it
//! into view, and outlines it for a moment.

use std::time::Duration;

use gpui::{App, Bounds, Context, Pixels, Point, Task, point, px};
use pob_build::{CalcRowView, CalcSectionView};
use pob_session::views::calcs_tab::{
    CalcSubject, CalcsOptions, MINION_PREFIX, clamped_group_index,
};

use super::CalcsTab;
use super::inspection::InspectStatus;
use crate::dialogs::quick_switcher::{CalcStat, StatEntry};

/// How long the stat that the switcher went to stays outlined.
const FLASH_TIME: Duration = Duration::from_millis(1600);
/// Most paints that scroll to the stat while the cards take their measured heights.
const SCROLL_TRIES: u8 = 8;

/// The outlined stat, and the id of its cell when only this cell of the row has the outline.
pub(super) struct FlashTarget {
    pub(super) stat: CalcStat,
    pub(super) cell: Option<String>,
}

/// The stat that the tab went to, while it is outlined.
pub(super) struct StatFlash {
    target: FlashTarget,
    /// The scroll to the stat, until it is in place. A popped-out section needs none.
    scroll: Option<ScrollToStat>,
    _clear: Task<()>,
}

#[derive(Default)]
struct ScrollToStat {
    tries: u8,
    /// The place of the stat in the content at the last paint.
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

/// The row of `sections` with the cell `id`.
fn stat_of_cell(sections: &[CalcSectionView], id: &str) -> Option<CalcStat> {
    sections.iter().find_map(|section| {
        section.sub_sections.iter().find_map(|sub| {
            let has_cell =
                |row: &CalcRowView| row.cells.iter().any(|cell| cell.id.as_deref() == Some(id));
            let index = sub.rows.iter().position(has_cell)?;
            Some(CalcStat {
                section: section.id.clone(),
                sub_section: sub.id.clone(),
                label: sub.rows[index].label.clone()?,
                occurrence: occurrence(&sub.rows, index),
            })
        })
    })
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

    /// Shows `stat`: selects its subject, expands its sub-section and the first one of its card
    /// (which hides the whole card), scrolls to it, and outlines it for [`FLASH_TIME`].
    pub fn show_stat(&mut self, stat: CalcStat, cx: &mut Context<Self>) {
        self.pending_breakdown = None;
        self.go_to(FlashTarget { stat, cell: None }, cx);
    }

    /// Shows the cell that explains the sidebar stat with the breakdown key `key`
    /// (`SidebarRow::breakdown`): selects the main skill group, and the player or the minion of the
    /// stat, then goes to the cell as [`Self::show_stat`] does. Returns `false` when no cell
    /// explains the stat. While the calculation of the main group runs, it returns `true` and goes
    /// to the cell when the calculation ends.
    pub fn show_breakdown(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        let main_group = {
            let build = self.session.read(cx).build();
            build.and_then(|build| clamped_group_index(build, build.main_socket_group))
        };
        if let Some(index) = main_group.filter(|_| self.group_index(cx) != main_group) {
            self.show_group(index, cx);
        }
        let options = CalcsOptions {
            show_minion: key.starts_with(MINION_PREFIX),
            ..self.options
        };
        self.set_options(options, cx);
        self.pending_breakdown = Some(key.to_owned());
        self.go_to_pending_breakdown(cx)
    }

    /// Goes to the cell of the asked breakdown when its calculation is ready. Returns `false` when
    /// no cell explains it.
    pub(super) fn go_to_pending_breakdown(&mut self, cx: &mut Context<Self>) -> bool {
        match self.inspection.status(self.query.as_ref()) {
            InspectStatus::Loading => return self.pending_breakdown.is_some(),
            InspectStatus::Ready | InspectStatus::Failed(_) => {}
        }
        let Some(key) = self.pending_breakdown.take() else {
            return false;
        };
        let target = self.session.read(cx).build().and_then(|build| {
            let inspected = self.inspection.inspected(self.query.as_ref(), build);
            let cell = inspected.stat_cells?.get(&key)?.clone();
            let stat = stat_of_cell(inspected.sections, &cell)?;
            Some(FlashTarget {
                stat,
                cell: Some(cell),
            })
        });
        let found = target.is_some();
        if let Some(target) = target {
            self.go_to(target, cx);
        }
        found
    }

    fn go_to(&mut self, target: FlashTarget, cx: &mut Context<Self>) {
        let stat = &target.stat;
        self.show_subject(CalcSubject::of(&stat.section), cx);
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
            target,
            scroll: (!popped_out).then(ScrollToStat::default),
            _clear: clear,
        });
        cx.notify();
    }

    /// The outlined stat, if any.
    #[must_use]
    pub fn flashed_stat(&self) -> Option<&CalcStat> {
        self.flash_target().map(|target| &target.stat)
    }

    pub(super) fn flash_target(&self) -> Option<&FlashTarget> {
        self.flash.as_ref().map(|flash| &flash.target)
    }

    /// Whether the page still scrolls to the outlined stat.
    pub(super) fn scrolls_to_stat(&self) -> bool {
        self.flash
            .as_ref()
            .is_some_and(|flash| flash.scroll.is_some())
    }

    /// Scrolls the page so that the outlined stat, painted at `row`, is in the middle. The layout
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
        let y = (viewport.size.height - row.size.height) / 2. - place.y;
        let next = point(offset.x, y.min(px(0.)).max(-max.y));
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
