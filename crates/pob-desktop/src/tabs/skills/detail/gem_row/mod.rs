//! One stateful row of the Skills tab gem table (existing gem or trailing empty add-gem slot).

mod render;

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    Bounds, Context, Entity, EventEmitter, Pixels, SharedString, Subscription, Task, Window,
    prelude::*,
};
use pob_app::{GemTooltip, GemUpdate, SkillEditPreview, StatDelta};
use pob_workbench::gems::GemSocket;
use pob_workbench::views::skill_views::GemView;
use pob_workbench::views::skill_views::display::CORRUPTION_OPTIONS;
use rubigo::{NumberField, NumberFieldEvent, Select, SelectEntry, SelectEvent};

use super::gem_select::{GemSelect, GemSelectEvent};
use super::previews::{
    HoverDiffState, SharedGemCatalog, query_skill_edit_preview, query_socketed_tooltip,
    show_skill_diffs,
};
use crate::workbench::{OwnedGemPick, WorkbenchStore};

pub(crate) const REMOVE_COL_W: f32 = 24.0;
pub(crate) const NAME_COL_W: f32 = 304.0;
pub(crate) const NUM_COL_W: f32 = 72.0;
pub(crate) const ENABLED_COL_W: f32 = 66.0;
pub(crate) const CORRUPT_COL_W: f32 = 136.0;

/// Events emitted by [`GemRowControls`] to [`super::SkillGroupDetail`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum GemRowEvent {
    /// Hover/focus support highlight changed on `gem_index`.
    HoverRow { gem_index: usize, active: bool },
    /// User Shift+Right-clicked a `PoE` 2 gem to edit its `BuildPlanner` note.
    OpenPlannerNote { gem_index: usize, name: String },
}

/// Stateful controls for one row of the gem table (slot `0..=gems.len()`).
pub(crate) struct GemRowControls {
    pub(super) store: Entity<WorkbenchStore>,
    pub(super) group_index: usize,
    pub(super) gem_index: usize,
    pub(super) gem: Option<GemView>,
    pub(super) matches_socket: bool,
    pub(super) highlighted: bool,
    pub(super) select: Entity<GemSelect>,
    pub(super) level_field: Entity<NumberField>,
    pub(super) quality_field: Entity<NumberField>,
    pub(super) count_field: Entity<NumberField>,
    pub(super) corruption_select: Entity<Select>,
    pub(super) hovered_quality: bool,
    pub(super) quality_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub(super) quality_tooltip: Option<GemTooltip>,
    pub(super) quality_deltas: Vec<StatDelta>,
    quality_task: Option<Task<()>>,
    pub(super) enabled_hover: HoverDiffState,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<GemRowEvent> for GemRowControls {}

impl GemRowControls {
    /// Creates controls for slot `(group_index, gem_index)`.
    pub(crate) fn new(
        store: Entity<WorkbenchStore>,
        group_index: usize,
        gem_index: usize,
        catalog: SharedGemCatalog,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let select =
            cx.new(|cx| GemSelect::new(store.clone(), group_index, gem_index, catalog, window, cx));
        let level_field = int_number_field(1.0, 40.0, window, cx);
        let quality_field = int_number_field(0.0, 100.0, window, cx);
        let count_field = int_number_field(0.0, 999.0, window, cx);
        let corruption_entries: Vec<SelectEntry> = CORRUPTION_OPTIONS
            .iter()
            .map(|&(_, label)| SelectEntry::option(label))
            .collect();
        let corruption_select = cx.new(|cx| {
            Select::new(
                SharedString::from(format!("gem-corrupt-{group_index}-{gem_index}")),
                corruption_entries,
                cx,
            )
            .aria_label("Corruption")
            .compact()
        });

        let subscriptions = vec![
            cx.subscribe(&select, |this, _, event: &GemSelectEvent, cx| {
                this.on_select_event(event, cx);
            }),
            cx.subscribe(&level_field, |this, _, event: &NumberFieldEvent, cx| {
                this.commit_numeric_field(
                    *event,
                    1,
                    40,
                    |gem| gem.level,
                    |val| GemUpdate {
                        level: Some(val),
                        ..GemUpdate::default()
                    },
                    cx,
                );
            }),
            cx.subscribe(&quality_field, |this, _, event: &NumberFieldEvent, cx| {
                this.commit_numeric_field(
                    *event,
                    0,
                    100,
                    |gem| gem.quality,
                    |val| GemUpdate {
                        quality: Some(val),
                        ..GemUpdate::default()
                    },
                    cx,
                );
            }),
            cx.subscribe(&count_field, |this, _, event: &NumberFieldEvent, cx| {
                this.commit_numeric_field(
                    *event,
                    0,
                    999,
                    |gem| Some(gem.count),
                    |val| GemUpdate {
                        count: Some(val),
                        ..GemUpdate::default()
                    },
                    cx,
                );
            }),
            cx.subscribe(&corruption_select, |this, _, event: &SelectEvent, cx| {
                this.on_corruption_change(*event, cx);
            }),
        ];

        Self {
            store,
            group_index,
            gem_index,
            gem: None,
            matches_socket: false,
            highlighted: false,
            select,
            level_field,
            quality_field,
            count_field,
            corruption_select,
            hovered_quality: false,
            quality_bounds: Rc::new(Cell::new(Bounds::default())),
            quality_tooltip: None,
            quality_deltas: Vec::new(),
            quality_task: None,
            enabled_hover: HoverDiffState::default(),
            _subscriptions: subscriptions,
        }
    }

    /// Underlying [`GemSelect`] combobox entity.
    #[must_use]
    pub(crate) const fn gem_select(&self) -> &Entity<GemSelect> {
        &self.select
    }

    /// Synchronizes row data, socket-match state, and support highlight from the detail pane.
    #[expect(
        clippy::too_many_arguments,
        reason = "Row sync supplies slot coordinates, gem view, socket match, support highlight, and shared catalog."
    )]
    pub(crate) fn sync(
        &mut self,
        group_index: usize,
        gem_index: usize,
        gem: Option<GemView>,
        matches_socket: bool,
        highlighted: bool,
        catalog: SharedGemCatalog,
        cx: &mut Context<Self>,
    ) {
        let changed =
            self.group_index != group_index || self.gem_index != gem_index || self.gem != gem;
        self.group_index = group_index;
        self.gem_index = gem_index;
        self.matches_socket = matches_socket;
        self.highlighted = highlighted;

        self.select.update(cx, |sel, cx| {
            sel.sync(group_index, gem_index, gem.clone(), catalog, cx);
        });

        if changed {
            self.quality_tooltip = None;
            self.quality_deltas.clear();
            self.quality_task = None;
            self.enabled_hover.clear_cached();
            self.sync_fields(gem.as_ref(), cx);
            self.gem = gem;
        }
        cx.notify();
    }

    fn sync_fields(&self, gem: Option<&GemView>, cx: &mut Context<Self>) {
        let disabled = gem.is_none_or(|g| g.is_granted);
        sync_num_field(
            &self.level_field,
            gem.and_then(|g| g.level).map(f64::from),
            disabled,
            cx,
        );
        sync_num_field(
            &self.quality_field,
            gem.and_then(|g| g.quality).map(f64::from),
            disabled,
            cx,
        );
        sync_num_field(
            &self.count_field,
            gem.map(|g| f64::from(g.count)),
            disabled,
            cx,
        );
        if let Some(corr) = gem.and_then(|g| g.corruption) {
            let idx = CORRUPTION_OPTIONS
                .iter()
                .position(|&(c, _)| c == corr)
                .unwrap_or(0);
            self.corruption_select.update(cx, |s, cx| {
                s.set_selected(Some(idx), cx);
                s.set_disabled(disabled, cx);
            });
        }
    }

    fn on_select_event(&mut self, event: &GemSelectEvent, cx: &mut Context<Self>) {
        let (gi, idx) = (self.group_index, self.gem_index);
        match event {
            GemSelectEvent::Pick(pick) => {
                let pick: OwnedGemPick = pick.clone();
                if self.gem.is_some() {
                    self.store
                        .update(cx, |store, cx| store.replace_gem(gi, idx, pick, cx));
                } else {
                    self.store
                        .update(cx, |store, cx| store.add_gem(gi, pick, cx));
                }
            }
            GemSelectEvent::Remove => {
                if self.gem.is_some() {
                    self.store
                        .update(cx, |store, cx| store.remove_gem(gi, idx, cx));
                }
            }
            GemSelectEvent::OpenPlannerNote => {
                if let Some(gem) = &self.gem {
                    cx.emit(GemRowEvent::OpenPlannerNote {
                        gem_index: idx,
                        name: gem.name_spec.clone(),
                    });
                }
            }
            GemSelectEvent::RowActive(active) => {
                cx.emit(GemRowEvent::HoverRow {
                    gem_index: idx,
                    active: *active,
                });
            }
        }
    }

    fn commit_numeric_field(
        &self,
        event: NumberFieldEvent,
        min: u32,
        max: u32,
        current: fn(&GemView) -> Option<u32>,
        build_patch: fn(u32) -> GemUpdate,
        cx: &mut Context<Self>,
    ) {
        let NumberFieldEvent::Commit(Some(val)) = event else {
            return;
        };
        let Some(gem) = &self.gem else {
            return;
        };
        let next = clamp_u32(val, min, max);
        if current(gem) == Some(next) {
            return;
        }
        let (gi, idx) = (self.group_index, self.gem_index);
        self.store.update(cx, |store, cx| {
            store.update_gem(gi, idx, build_patch(next), cx);
        });
    }

    fn on_corruption_change(&self, event: SelectEvent, cx: &mut Context<Self>) {
        let SelectEvent::Change(idx) = event else {
            return;
        };
        let Some(&(corr, _)) = CORRUPTION_OPTIONS.get(idx) else {
            return;
        };
        if self.gem.as_ref().and_then(|g| g.corruption) == Some(corr) {
            return;
        }
        let (gi, gem_idx) = (self.group_index, self.gem_index);
        self.store.update(cx, |store, cx| {
            store.update_gem(
                gi,
                gem_idx,
                GemUpdate {
                    corruption: Some(corr),
                    ..GemUpdate::default()
                },
                cx,
            );
        });
    }

    pub(super) fn on_hover_quality(&mut self, hovered: bool, cx: &mut Context<Self>) {
        self.hovered_quality = hovered;
        if !hovered {
            cx.notify();
            return;
        }
        let Some(gem) = self.gem.clone() else {
            return;
        };
        let store_ref = self.store.read(cx);
        let (game, revision, diffs) = (
            store_ref.active_game(),
            store_ref.build_revision(),
            show_skill_diffs(store_ref),
        );
        let tip_task = query_socketed_tooltip(
            store_ref,
            game,
            GemSocket {
                group_index: self.group_index,
                gem_index: self.gem_index,
            },
            gem.name_spec,
            gem.skill_id,
            cx,
        );
        let diff_task = diffs.then(|| {
            query_skill_edit_preview(
                store_ref,
                SkillEditPreview::GemQuality {
                    group_index: self.group_index,
                    gem_index: self.gem_index,
                },
                cx,
            )
        });
        self.quality_task = Some(cx.spawn(async move |this, cx| {
            let loaded = tip_task.await;
            let deltas = match diff_task {
                Some(t) => t.await,
                None => Vec::new(),
            };
            let _ = this.update(cx, |row, cx| {
                if row.store.read(cx).build_revision() == revision {
                    row.quality_tooltip = loaded.tooltip.ok();
                    row.quality_deltas = deltas;
                    cx.notify();
                }
            });
        }));
        cx.notify();
    }

    pub(super) fn on_hover_enabled(&mut self, hovered: bool, cx: &mut Context<Self>) {
        let should_query = self.gem.is_some();
        let edit = SkillEditPreview::ToggleGem {
            group_index: self.group_index,
            gem_index: self.gem_index,
        };
        HoverDiffState::set_hovered(
            self,
            hovered,
            should_query,
            edit,
            |row| &mut row.enabled_hover,
            |row| &row.store,
            cx,
        );
    }
}

fn int_number_field(
    min: f64,
    max: f64,
    window: &mut Window,
    cx: &mut Context<GemRowControls>,
) -> Entity<NumberField> {
    cx.new(|cx| {
        NumberField::new(None, window, cx)
            .integer()
            .range(min, max)
            .compact(cx)
    })
}

fn sync_num_field(
    field: &Entity<NumberField>,
    value: Option<f64>,
    disabled: bool,
    cx: &mut Context<GemRowControls>,
) {
    field.update(cx, |f, cx| {
        if f.value() != value {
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
