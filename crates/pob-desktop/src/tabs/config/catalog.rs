//! The config options of a game as a view loads them, and the columns of their sections.
//! Upstream packs the sections in the height of its view, so a view measures itself and each
//! section after a frame and packs them again when a size changes.

use std::collections::HashMap;
use std::sync::Arc;

use gpui::{
    App, Bounds, Context, Entity, IntoElement, Pixels, ScrollHandle, Styled, Task, WeakEntity,
    canvas, px,
};
use pob_build::ConfigSectionView;
use pob_core::Game;
use pob_session::views::config_tab::layout::{SectionSize, column_count, section_positions};

use crate::session::SessionController;

/// The height of a section before the first measure: a collapsed section.
const UNMEASURED_HEIGHT: f32 = 34.;

/// The config options of a game, as a view loads them.
#[derive(Default)]
pub(crate) enum Catalog {
    /// The game data of the build is not loaded.
    #[default]
    Unloaded,
    Loading {
        _task: Task<()>,
    },
    Ready(Arc<[ConfigSectionView]>),
    Failed(String),
}

impl Catalog {
    /// The loaded sections.
    pub(crate) fn sections(&self) -> Option<Arc<[ConfigSectionView]>> {
        match self {
            Self::Ready(sections) => Some(Arc::clone(sections)),
            Self::Unloaded | Self::Loading { .. } | Self::Failed(_) => None,
        }
    }

    /// Loads the options of `game`, or forgets them for `None`. `get` finds the catalog and its
    /// game in the view, so that a late response of another game changes nothing.
    pub(crate) fn load<V: 'static>(
        session: &Entity<SessionController>,
        game: Option<Game>,
        cx: &mut Context<V>,
        get: fn(&mut V) -> (&mut Self, Option<Game>),
    ) -> Self {
        let Some(game) = game else {
            return Self::Unloaded;
        };
        let request = session
            .read(cx)
            .query(move |workbench| workbench.list_config_options(game), cx);
        Self::Loading {
            _task: cx.spawn(async move |view, cx| {
                let result = request.await;
                let _ = view.update(cx, |view, cx| {
                    let (catalog, loaded) = get(view);
                    if loaded == Some(game) {
                        *catalog = match result {
                            Ok(sections) => Self::Ready(sections.into()),
                            Err(error) => Self::Failed(error.to_string()),
                        };
                        cx.notify();
                    }
                });
            }),
        }
    }
}

/// The measured sizes of the view and of the sections, and the size of a section box.
pub(crate) struct CatalogLayout {
    section_width: f32,
    section_gap: f32,
    /// The bounds of the scrolled view.
    view: Bounds<Pixels>,
    /// The top of the grid of sections, as if the view did not scroll.
    grid_top: Pixels,
    grid_width: Pixels,
    heights: HashMap<String, Pixels>,
}

impl CatalogLayout {
    /// The layout of sections `section_width` wide, with `section_gap` between them.
    pub(crate) fn new(section_width: f32, section_gap: f32) -> Self {
        Self {
            section_width,
            section_gap,
            view: Bounds::default(),
            grid_top: Pixels::ZERO,
            grid_width: Pixels::ZERO,
            heights: HashMap::new(),
        }
    }

    /// The indices of the sections, each a preferred column and a name, in each column.
    pub(crate) fn columns<'a>(
        &self,
        sections: impl IntoIterator<Item = (Option<u8>, &'a str)>,
    ) -> Vec<Vec<usize>> {
        let sizes: Vec<_> = sections
            .into_iter()
            .map(|(column, name)| SectionSize {
                column,
                height: self
                    .heights
                    .get(name)
                    .map_or(UNMEASURED_HEIGHT, |height| f32::from(*height)),
            })
            .collect();
        let count = column_count(f32::from(self.grid_width), self.section_width);
        let height = f32::from(self.view.bottom() - self.grid_top);
        let mut columns = vec![Vec::new(); count];
        for (index, position) in section_positions(&sizes, count, height, self.section_gap)
            .into_iter()
            .enumerate()
        {
            if let Some(column) = columns.get_mut(position.column) {
                column.push(index);
            }
        }
        columns
    }

    /// An empty element that measures the scrolled view.
    pub(crate) fn measure_view<V: 'static>(
        &self,
        cx: &Context<V>,
        get: fn(&mut V) -> &mut Self,
    ) -> impl IntoElement {
        let view = cx.weak_entity();
        let previous = self.view;
        canvas(
            move |bounds, window, cx| {
                update_after_frame(view, get, bounds != previous, window, cx, move |layout| {
                    layout.view = bounds;
                });
            },
            |_, (), _, _| {},
        )
        .absolute()
        .inset_0()
    }

    /// An empty element that measures the grid of sections in the view that `scroll` scrolls.
    pub(crate) fn measure_grid<V: 'static>(
        &self,
        scroll: &ScrollHandle,
        cx: &Context<V>,
        get: fn(&mut V) -> &mut Self,
    ) -> impl IntoElement {
        let view = cx.weak_entity();
        let (top, width) = (self.grid_top, self.grid_width);
        let scroll = scroll.clone();
        canvas(
            move |bounds, window, cx| {
                let grid_top = bounds.top() - scroll.offset().y;
                let changed = differs(grid_top, top) || differs(bounds.size.width, width);
                update_after_frame(view, get, changed, window, cx, move |layout| {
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
    pub(crate) fn measure_section<V: 'static>(
        &self,
        name: &str,
        cx: &Context<V>,
        get: fn(&mut V) -> &mut Self,
    ) -> impl IntoElement {
        let view = cx.weak_entity();
        let previous = self.heights.get(name).copied();
        let name = name.to_owned();
        canvas(
            move |bounds, window, cx| {
                let height = bounds.size.height;
                let changed = previous.is_none_or(|previous| differs(previous, height));
                update_after_frame(view, get, changed, window, cx, move |layout| {
                    layout.heights.insert(name, height);
                });
            },
            |_, (), _, _| {},
        )
        .absolute()
        .inset_0()
    }
}

/// Runs `update` on the layout of the view after the frame when `changed`, and draws again.
fn update_after_frame<V: 'static>(
    view: WeakEntity<V>,
    get: fn(&mut V) -> &mut CatalogLayout,
    changed: bool,
    window: &mut gpui::Window,
    cx: &mut App,
    update: impl FnOnce(&mut CatalogLayout) + 'static,
) {
    if changed {
        window.defer(cx, move |_, cx| {
            let _ = view.update(cx, |view, cx| {
                update(get(view));
                cx.notify();
            });
        });
    }
}

fn differs(left: Pixels, right: Pixels) -> bool {
    (left - right).abs() > px(0.5)
}
