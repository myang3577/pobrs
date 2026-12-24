//! One stateful row of the Skills tab gem table (existing gem or trailing empty add-gem slot).

mod gain;
mod menu;
mod numeric;
mod render;

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Context, Div, Entity, EventEmitter, Pixels, SharedString,
    Subscription, Task, Window, div, prelude::*, px,
};
use pob_build::{GemTooltip, GemUpdate, PreviewStatDelta, SkillEditPreview};
use pob_session::gems::GemSocket;
use pob_session::views::skill_views::GemView;
use pob_session::views::skill_views::count_input::MAX_COUNT_INPUT;
use pob_session::views::skill_views::display::CORRUPTION_OPTIONS;
use rubigo::{NumberField, NumberFieldEvent, Select, SelectEntry, SelectEvent, TextInputEvent};

use super::GroupIdentity;
use super::gains::GainCell;
use super::gem_select::{GemSelect, GemSelectEvent};
use super::preview_trigger::PreviewTrigger;
use super::previews::{
    HoverDiffState, SharedGemCatalog, query_skill_edit_preview, query_socketed_tooltip,
};
use crate::session::{OwnedGemPick, SessionController};
use crate::widgets::gem_tooltip::render_gem_quality_tooltip;
use crate::widgets::keywords::{TooltipCard, TooltipLock};
use numeric::{COUNT_SPEC, LEVEL_SPEC, NumericEdit, QUALITY_SPEC, number_field, sync_num_field};

pub(super) const NUM_COL_W: f32 = 54.0;
/// Width of the toggle and the remove button.
pub(super) const ACTIONS_COL_W: f32 = 62.0;

/// The column of the gem art and name, which takes most of the free width.
pub(super) fn name_column() -> Div {
    div()
        .flex_grow(2.)
        .flex_shrink_1()
        .flex_basis(px(200.))
        .min_w_0()
}

/// The column of the damage that a support adds.
pub(super) fn gain_column() -> Div {
    div()
        .flex_grow(1.)
        .flex_shrink_1()
        .flex_basis(px(120.))
        .min_w_0()
}

/// What the detail panel gives a row on each sync.
pub(super) struct GemRowData {
    /// The gem, or nothing for the row that adds a gem.
    pub(super) gem: Option<GemView>,
    /// Whether the item has a socket of the color of the gem.
    pub(super) matches_socket: bool,
    /// Whether the hovered gem supports this one, or the reverse.
    pub(super) highlighted: bool,
    pub(super) gain: GainCell,
}

/// Events emitted by [`GemRowControls`] to [`super::SkillGroupDetail`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum GemRowEvent {
    /// Hover/focus support highlight changed on `gem_index`.
    HoverRow { gem_index: usize, active: bool },
    /// User chose "Add note..." in the menu of a `PoE` 2 gem to edit its `BuildPlanner` note.
    OpenPlannerNote { gem_index: usize, name: String },
}

/// Frozen quality tooltip payload and anchor while Alt locks it in place.
#[derive(Clone)]
pub(super) struct LockedQualityTooltip {
    /// The group and the row of the gem.
    pub(super) socket: (usize, usize),
    pub(super) name_spec: String,
    pub(super) bounds: Bounds<Pixels>,
    pub(super) tooltip: Option<GemTooltip>,
    pub(super) deltas: Vec<PreviewStatDelta>,
}

impl TooltipCard for LockedQualityTooltip {
    fn id(&self) -> String {
        let (group, gem) = self.socket;
        format!("gem-quality-{group}-{gem}-{}", self.name_spec)
    }

    fn card(&self, _: &mut Window, cx: &mut App) -> Option<AnyElement> {
        render_gem_quality_tooltip(self.tooltip.as_ref(), &self.deltas, cx)
            .map(IntoElement::into_any_element)
    }
}

/// Stateful controls for one row of the gem table (slot `0..=gems.len()`).
pub(crate) struct GemRowControls {
    pub(super) session: Entity<SessionController>,
    pub(super) group_index: usize,
    pub(super) gem_index: usize,
    pub(super) identity: Option<GroupIdentity>,
    pub(super) gem: Option<GemView>,
    pub(super) matches_socket: bool,
    pub(super) highlighted: bool,
    gain: GainCell,
    pub(super) select: Entity<GemSelect>,
    pub(super) level_field: Entity<NumberField>,
    level_edit: Option<NumericEdit>,
    pub(super) quality_field: Entity<NumberField>,
    quality_edit: Option<NumericEdit>,
    pub(super) count_field: Entity<NumberField>,
    count_edit: Option<NumericEdit>,
    pub(super) corruption_select: Entity<Select>,
    pub(super) hovered_quality: bool,
    pub(super) quality_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub(super) quality_tooltip: Option<GemTooltip>,
    pub(super) quality_deltas: Vec<PreviewStatDelta>,
    pub(super) quality_lock: TooltipLock<LockedQualityTooltip>,
    quality_task: Option<Task<()>>,
    pub(super) enabled_hover: HoverDiffState,
    pub(super) quality_trigger: PreviewTrigger<Self>,
    pub(super) enabled_trigger: PreviewTrigger<Self>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<GemRowEvent> for GemRowControls {}

impl GemRowControls {
    /// Creates controls for slot `(group_index, gem_index)`.
    pub(crate) fn new(
        session: Entity<SessionController>,
        group_index: usize,
        gem_index: usize,
        catalog: SharedGemCatalog,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let select = cx
            .new(|cx| GemSelect::new(session.clone(), group_index, gem_index, catalog, window, cx));
        let level_field = number_field("Level", 1.0..=40.0, true, window, cx);
        let quality_field = number_field("Quality", 0.0..=100.0, true, window, cx);
        let count_field = number_field("Count", 0.0..=MAX_COUNT_INPUT, false, window, cx);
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

        let mut subscriptions = vec![
            cx.subscribe(&select, |this, _, event: &GemSelectEvent, cx| {
                this.on_select_event(event, cx);
            }),
            cx.subscribe(&corruption_select, |this, _, event: &SelectEvent, cx| {
                this.on_corruption_change(*event, cx);
            }),
        ];
        for (field, spec) in [
            (&level_field, &LEVEL_SPEC),
            (&quality_field, &QUALITY_SPEC),
            (&count_field, &COUNT_SPEC),
        ] {
            let input = field.read(cx).input().clone();
            subscriptions.push(
                cx.subscribe(&input, move |this, _, event: &TextInputEvent, _| {
                    this.on_numeric_input(*event, spec);
                }),
            );
            subscriptions.push(cx.subscribe(
                field,
                move |this, field, event: &NumberFieldEvent, cx| {
                    this.commit_numeric_field(&field, *event, spec, cx);
                },
            ));
        }

        Self {
            session,
            group_index,
            gem_index,
            identity: None,
            gem: None,
            matches_socket: false,
            highlighted: false,
            gain: GainCell::Blank,
            select,
            level_field,
            level_edit: None,
            quality_field,
            quality_edit: None,
            count_field,
            count_edit: None,
            corruption_select,
            hovered_quality: false,
            quality_bounds: Rc::new(Cell::new(Bounds::default())),
            quality_tooltip: None,
            quality_deltas: Vec::new(),
            quality_lock: TooltipLock::default(),
            quality_task: None,
            enabled_hover: HoverDiffState::default(),
            quality_trigger: PreviewTrigger::new(
                |row: &mut Self| &mut row.quality_trigger,
                Self::on_hover_quality,
                window,
                cx,
            ),
            enabled_trigger: PreviewTrigger::new(
                |row: &mut Self| &mut row.enabled_trigger,
                Self::on_hover_enabled,
                window,
                cx,
            ),
            _subscriptions: subscriptions,
        }
    }

    /// Underlying [`GemSelect`] combobox entity.
    #[must_use]
    pub(crate) const fn gem_select(&self) -> &Entity<GemSelect> {
        &self.select
    }

    /// Synchronizes the slot, the gem, and its marks from the detail panel.
    pub(super) fn sync(
        &mut self,
        group_index: usize,
        gem_index: usize,
        data: GemRowData,
        catalog: SharedGemCatalog,
        cx: &mut Context<Self>,
    ) {
        let gem = data.gem;
        let next_id = GroupIdentity::from_session(self.session.read(cx), group_index);
        let slot_changed = self.identity != next_id || self.gem_index != gem_index;
        let gem_changed = self.gem != gem;
        self.group_index = group_index;
        self.gem_index = gem_index;
        self.identity = next_id;
        self.matches_socket = data.matches_socket;
        self.highlighted = data.highlighted;
        self.gain = data.gain;

        self.select.update(cx, |sel, cx| {
            sel.sync(group_index, gem_index, gem.clone(), catalog, cx);
        });

        if slot_changed || gem_changed {
            self.quality_tooltip = None;
            self.quality_deltas.clear();
            self.quality_lock.clear();
            self.quality_task = None;
            self.enabled_hover.clear_cached();
            self.sync_fields(gem.as_ref(), slot_changed, cx);
            self.gem = gem;
        }
        cx.notify();
    }

    fn sync_fields(&self, gem: Option<&GemView>, reset_all: bool, cx: &mut Context<Self>) {
        let disabled = gem.is_none_or(|g| g.is_granted);
        if reset_all || self.level_edit.is_none() {
            sync_num_field(
                &self.level_field,
                gem.and_then(|g| g.level).map(f64::from),
                disabled,
                reset_all,
                cx,
            );
        }
        if reset_all || self.quality_edit.is_none() {
            sync_num_field(
                &self.quality_field,
                gem.and_then(|g| g.quality).map(f64::from),
                disabled,
                reset_all,
                cx,
            );
        }
        if reset_all || self.count_edit.is_none() {
            sync_num_field(
                &self.count_field,
                gem.map(|g| g.count.get()),
                disabled,
                reset_all,
                cx,
            );
        }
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
                    self.session
                        .update(cx, |session, cx| session.replace_gem(gi, idx, pick, cx));
                } else {
                    self.session
                        .update(cx, |session, cx| session.add_gem(gi, pick, cx));
                }
            }
            GemSelectEvent::Remove => {
                if self.gem.is_some() {
                    self.session
                        .update(cx, |session, cx| session.remove_gem(gi, idx, cx));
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
        self.session.update(cx, |session, cx| {
            session.update_gem(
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
        let session_ref = self.session.read(cx);
        let (game, revision) = (session_ref.active_game(), session_ref.build_revision());
        let tip_task = query_socketed_tooltip(
            session_ref,
            game,
            GemSocket {
                group_index: self.group_index,
                gem_index: self.gem_index,
            },
            gem.name_spec,
            gem.skill_id,
            cx,
        );
        let diff_task = query_skill_edit_preview(
            session_ref,
            SkillEditPreview::GemQuality {
                group_index: self.group_index,
                gem_index: self.gem_index,
            },
            cx,
        );
        self.quality_task = Some(cx.spawn(async move |this, cx| {
            let loaded = tip_task.await;
            let deltas = diff_task.await;
            let _ = this.update(cx, |row, cx| {
                if row.session.read(cx).build_revision() == revision {
                    let tooltip = loaded.tooltip.ok();
                    row.quality_lock.update_locked(|locked| {
                        if locked.tooltip.is_none() {
                            locked.tooltip.clone_from(&tooltip);
                            locked.deltas.clone_from(&deltas);
                        }
                    });
                    row.quality_tooltip = tooltip;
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
            |row| &row.session,
            cx,
        );
    }
}
