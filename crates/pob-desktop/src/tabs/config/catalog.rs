//! The columns of the sections. Upstream packs the sections in the height of its view, so the
//! tab measures the view and each section after a frame and packs them again when a size changes.

use std::collections::HashMap;

use gpui::{
    App, Bounds, Context, IntoElement, Pixels, ScrollHandle, Styled, WeakEntity, canvas, px,
};
use pob_workbench::views::config_tab::layout::{
    SECTION_GAP, SECTION_WIDTH, SectionSize, column_count, section_positions,
};

use super::ConfigTab;
use super::row::SectionModel;

/// The height of a section before the first measure: a collapsed section.
const UNMEASURED_HEIGHT: f32 = 34.;

/// The measured sizes of the view and of the sections.
#[derive(Default)]
pub(super) struct CatalogLayout {
    /// The bounds of the scrolled view.
    view: Bounds<Pixels>,
    /// The top of the grid of sections, as if the view did not scroll.
    grid_top: Pixels,
    grid_width: Pixels,
    heights: HashMap<String, Pixels>,
}

impl CatalogLayout {
    /// The indices of `sections` in each column, in order.
    pub(super) fn columns(&self, sections: &[SectionModel]) -> Vec<Vec<usize>> {
        let sizes: Vec<_> = sections
            .iter()
            .map(|section| SectionSize {
                column: section.column,
                height: self
                    .heights
                    .get(&section.name)
                    .map_or(UNMEASURED_HEIGHT, |height| f32::from(*height)),
            })
            .collect();
        let count = column_count(f32::from(self.grid_width), SECTION_WIDTH);
        let height = f32::from(self.view.bottom() - self.grid_top);
        let mut columns = vec![Vec::new(); count];
        for (index, position) in section_positions(&sizes, count, height, SECTION_GAP)
            .into_iter()
            .enumerate()
        {
            if let Some(column) = columns.get_mut(position.column) {
                column.push(index);
            }
        }
        columns
    }
}

/// Runs `update` on the tab after the frame when `changed`, and draws again.
fn update_after_frame(
    tab: WeakEntity<ConfigTab>,
    changed: bool,
    window: &mut gpui::Window,
    cx: &mut App,
    update: impl FnOnce(&mut CatalogLayout) + 'static,
) {
    if changed {
        window.defer(cx, move |_, cx| {
            let _ = tab.update(cx, |tab, cx| {
                update(&mut tab.layout);
                cx.notify();
            });
        });
    }
}

fn differs(left: Pixels, right: Pixels) -> bool {
    (left - right).abs() > px(0.5)
}

impl ConfigTab {
    /// An empty element that measures the scrolled view.
    pub(super) fn measure_view(&self, cx: &Context<Self>) -> impl IntoElement {
        let tab = cx.weak_entity();
        let previous = self.layout.view;
        canvas(
            move |bounds, window, cx| {
                update_after_frame(tab, bounds != previous, window, cx, move |layout| {
                    layout.view = bounds;
                });
            },
            |_, (), _, _| {},
        )
        .absolute()
        .inset_0()
    }

    /// An empty element that measures the grid of sections.
    pub(super) fn measure_grid(&self, cx: &Context<Self>) -> impl IntoElement {
        let tab = cx.weak_entity();
        let (top, width) = (self.layout.grid_top, self.layout.grid_width);
        let scroll: ScrollHandle = self.scroll.clone();
        canvas(
            move |bounds, window, cx| {
                let grid_top = bounds.top() - scroll.offset().y;
                let changed = differs(grid_top, top) || differs(bounds.size.width, width);
                update_after_frame(tab, changed, window, cx, move |layout| {
                    layout.grid_top = grid_top;
                    layout.grid_width = bounds.size.width;
                });
            },
            |_, (), _, _| {},
        )
        .absolute()
        .inset_0()
    }

    /// An empty element that measures the section named `name`.
    pub(super) fn measure_section(&self, name: &str, cx: &Context<Self>) -> impl IntoElement {
        let tab = cx.weak_entity();
        let previous = self.layout.heights.get(name).copied();
        let name = name.to_owned();
        canvas(
            move |bounds, window, cx| {
                let height = bounds.size.height;
                let changed = previous.is_none_or(|previous| differs(previous, height));
                update_after_frame(tab, changed, window, cx, move |layout| {
                    layout.heights.insert(name, height);
                });
            },
            |_, (), _, _| {},
        )
        .absolute()
        .inset_0()
    }
}
