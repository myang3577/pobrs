//! Core state and catalog synchronization for the Timeless Jewel Finder modal.

use gpui::{
    AnyElement, App, Context, Entity, InteractiveElement, IntoElement, ParentElement, ScrollHandle,
    Styled, Subscription, Task, Window, div, px, rgba,
};
use pob_build::{
    TimelessConquerorOption, TimelessFinderCatalog, TimelessJewelTypeOption, TimelessModOption,
    TimelessNodeOption, TimelessSeedSearchRequest, TimelessSeedSearchResult, TimelessSocketOption,
};
use pob_core::Game;
use pob_session::settings::view_state::TimelessFinderView;
use rubigo::{Select, SelectEntry, SelectOption, Slider, TextArea, TextInput, Theme};
use rustc_hash::FxHashSet;

use super::controls::{build_controls, wire_subscriptions};
use super::saved::{
    MILITANT_FAITH, RECLAIMED_MALEVOLENCE, initial_jewel_type, saved_conqueror_name,
};
use super::search_list::{NodeWeights, ascendancy_outcome, has_second_stat, is_ascendancy_outcome};
use super::trade::TimelessTrade;
use crate::session::{CancelableTask, SessionController};
use crate::tabs::tree::TreeTab;
use crate::tabs::tree::raster::SocketPreview;
use crate::tabs::tree::toolbar::power_stats::timeless_fallback_stats;

/// Side of the Timeless Jewel socket tree preview, in pixels (`TimelessJewelSocketControl.lua`).
const SOCKET_PREVIEW_SIDE: f64 = 300.0;

/// Active list tab in the lower-left pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SearchListTab {
    Desired,
    Fallback,
}

impl SearchListTab {
    /// Tab button text and accessible name of the list text area.
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Desired => "Desired Nodes",
            Self::Fallback => "Fallback Nodes",
        }
    }
}

/// Active async operation locking the form fieldset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PendingOp {
    Search,
    Apply,
}

/// Entity owning all state and child controls for one open Timeless Jewel Finder dialog.
pub(crate) struct TimelessFinderEntity {
    pub(crate) session: Entity<SessionController>,
    pub(crate) tree: Entity<TreeTab>,
    pub(crate) socket_preview: SocketPreview,
    pub(crate) build_generation: u64,
    pub(super) game: Game,
    pub(crate) saved: TimelessFinderView,
    pub(crate) jewel_type: u8,
    pub(crate) conqueror_pick: Option<String>,
    pub(crate) socket_pick: Option<u32>,
    pub(crate) allocated_only: bool,
    pub(crate) node_distance: u32,
    pub(crate) protected_nodes: Vec<u32>,
    pub(crate) total_min_weight: Option<f64>,
    pub(crate) weights: NodeWeights,
    pub(crate) selected_mod_id: Option<String>,
    pub(crate) active_tab: SearchListTab,

    pub(crate) catalog: Option<TimelessFinderCatalog>,
    pub(crate) catalog_pending: bool,
    pub(crate) catalog_error: Option<String>,
    pub(super) catalog_req_id: u64,
    pub(super) catalog_task: Option<Task<()>>,

    pub(crate) fallback_stats: Vec<(String, String)>,
    pub(crate) fallback_pending: bool,
    pub(crate) fallback_error: Option<String>,
    pub(super) fallback_req_id: u64,
    pub(super) fallback_task: Option<Task<()>>,

    pub(crate) op_pending: Option<PendingOp>,
    pub(crate) op_error: Option<String>,
    pub(crate) searched: Option<TimelessSeedSearchRequest>,
    pub(crate) result: Option<TimelessSeedSearchResult>,
    pub(crate) added_seeds: FxHashSet<u32>,
    pub(super) op_req_id: u64,
    pub(super) op_task: Option<CancelableTask>,

    pub(crate) jewel_select: Entity<Select>,
    pub(crate) conqueror_select: Entity<Select>,
    pub(crate) socket_select: Entity<Select>,
    pub(crate) outcome_select: Entity<Select>,
    pub(crate) devotion1_select: Entity<Select>,
    pub(crate) devotion2_select: Entity<Select>,
    pub(crate) node_select: Entity<Select>,
    pub(crate) fallback_select: Entity<Select>,
    pub(crate) distance_slider: Entity<Slider>,
    pub(crate) primary_slider: Entity<Slider>,
    pub(crate) secondary_slider: Entity<Slider>,
    pub(crate) minimum_slider: Entity<Slider>,
    pub(crate) total_min_input: Entity<TextInput>,
    pub(crate) list_input: Entity<TextArea>,
    pub(crate) results_scroll: ScrollHandle,

    pub(super) jewel_ids: Vec<u8>,
    pub(super) conqueror_names: Vec<String>,
    pub(super) socket_ids: Vec<u32>,
    pub(super) outcome_ids: Vec<Option<String>>,
    pub(super) node_ids: Vec<Option<String>>,
    /// The trade search of the seeds of the results.
    pub(super) trade: TimelessTrade,
    _subscriptions: Vec<Subscription>,
}

impl TimelessFinderEntity {
    /// Creates a new Timeless Jewel Finder modal initialized from the active build's saved
    /// `<TimelessData>`.
    pub(crate) fn new(
        session: Entity<SessionController>,
        tree: Entity<TreeTab>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (generation, game, saved) = {
            let session = session.read(cx);
            let saved = session
                .build()
                .map_or_else(default_timeless_view, |b| b.view_state.timeless.clone());
            (session.build_generation(), session.active_game(), saved)
        };
        let jewel_type = initial_jewel_type(game, &saved);
        let socket_pick = saved
            .socket
            .filter(|&s| s >= 0)
            .and_then(|s| u32::try_from(s).ok());
        let allocated_only = saved.socket_filter;
        let node_distance = saved.socket_filter_distance.min(10);
        let fallback_stats = timeless_fallback_stats(game);
        let controls = build_controls(&saved, node_distance, &fallback_stats, window, cx);
        let subscriptions = wire_subscriptions(&controls, cx);

        let mut entity = Self {
            session,
            tree,
            socket_preview: SocketPreview::with_side(SOCKET_PREVIEW_SIDE),
            build_generation: generation,
            game,
            saved,
            jewel_type,
            conqueror_pick: None,
            socket_pick,
            allocated_only,
            node_distance,
            protected_nodes: Vec::new(),
            total_min_weight: None,
            weights: NodeWeights::default(),
            selected_mod_id: None,
            active_tab: SearchListTab::Desired,
            catalog: None,
            catalog_pending: false,
            catalog_error: None,
            catalog_req_id: 0,
            catalog_task: None,
            fallback_stats,
            fallback_pending: false,
            fallback_error: None,
            fallback_req_id: 0,
            fallback_task: None,
            op_pending: None,
            op_error: None,
            searched: None,
            result: None,
            added_seeds: FxHashSet::default(),
            op_req_id: 0,
            op_task: None,
            jewel_select: controls.jewel_select,
            conqueror_select: controls.conqueror_select,
            socket_select: controls.socket_select,
            outcome_select: controls.outcome_select,
            devotion1_select: controls.devotion1_select,
            devotion2_select: controls.devotion2_select,
            node_select: controls.node_select,
            fallback_select: controls.fallback_select,
            distance_slider: controls.distance_slider,
            primary_slider: controls.primary_slider,
            secondary_slider: controls.secondary_slider,
            minimum_slider: controls.minimum_slider,
            total_min_input: controls.total_min_input,
            list_input: controls.list_input,
            results_scroll: ScrollHandle::new(),
            jewel_ids: Vec::new(),
            conqueror_names: Vec::new(),
            socket_ids: Vec::new(),
            outcome_ids: Vec::new(),
            node_ids: vec![None],
            trade: TimelessTrade::new(game, cx),
            _subscriptions: subscriptions,
        };
        entity.load_catalog(cx);
        entity
    }

    /// Renders the 300x300 tree preview around the socket option at `entry_ix`, with a subtle
    /// center crosshair (`TimelessJewelSocketControl.lua:25-55`).
    pub(crate) fn render_socket_preview(
        &self,
        entry_ix: usize,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let &node_id = self.socket_ids.get(entry_ix)?;
        let revision = self.session.read(cx).build_revision();
        let image =
            self.socket_preview
                .image(&self.tree, node_id, revision, cx, |finder: &mut Self| {
                    &mut finder.socket_preview
                })?;
        let theme = Theme::get(cx);
        let crosshair = rgba(0xff_ff_ff_33);
        Some(
            div()
                .debug_selector(|| "timeless-socket-preview".to_owned())
                .relative()
                .flex_none()
                .size(px(300.))
                .border_1()
                .border_color(theme.colors.border_strong)
                .child(image)
                .child(
                    div()
                        .absolute()
                        .left(px(149.))
                        .top_0()
                        .w(px(2.))
                        .h_full()
                        .bg(crosshair),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(149.))
                        .left_0()
                        .h(px(2.))
                        .w_full()
                        .bg(crosshair),
                )
                .into_any_element(),
        )
    }

    pub(crate) fn current_jewel(&self) -> Option<&TimelessJewelTypeOption> {
        self.catalog
            .as_ref()?
            .jewel_types
            .iter()
            .find(|j| j.id == self.jewel_type)
    }

    pub(crate) fn current_conqueror(&self) -> Option<&TimelessConquerorOption> {
        let jewel = self.current_jewel()?;
        if let Some(pick) = &self.conqueror_pick
            && let Some(found) = jewel.conquerors.iter().find(|c| &c.name == pick)
        {
            return Some(found);
        }
        if let Some(saved_name) = saved_conqueror_name(jewel, &self.saved)
            && let Some(found) = jewel.conquerors.iter().find(|c| c.name == saved_name)
        {
            return Some(found);
        }
        jewel.conquerors.first()
    }

    pub(crate) fn current_socket(&self) -> Option<&TimelessSocketOption> {
        let sockets = &self.catalog.as_ref()?.sockets;
        if let Some(pick) = self.socket_pick
            && let Some(found) = sockets.iter().find(|s| s.node_id == pick)
        {
            return Some(found);
        }
        sockets
            .iter()
            .find(|s| s.allocated)
            .or_else(|| sockets.first())
    }

    pub(crate) fn protectable_nodes(&self) -> Vec<TimelessNodeOption> {
        let Some(catalog) = &self.catalog else {
            return Vec::new();
        };
        let mut nodes = match self.jewel_type {
            RECLAIMED_MALEVOLENCE => catalog.ascendancy_notables.clone(),
            MILITANT_FAITH => self
                .current_socket()
                .map_or_default(|s| s.allocated_notables.clone()),
            _ => Vec::new(),
        };
        nodes.sort_by(|a, b| a.name.cmp(&b.name));
        nodes
    }

    pub(crate) fn desired_text(&self) -> &str {
        self.saved.search_list.as_deref().unwrap_or("")
    }

    pub(crate) fn fallback_text(&self) -> &str {
        self.saved.search_list_fallback.as_deref().unwrap_or("")
    }

    pub(crate) fn active_list_text(&self) -> &str {
        match self.active_tab {
            SearchListTab::Desired => self.desired_text(),
            SearchListTab::Fallback => self.fallback_text(),
        }
    }

    pub(crate) fn selected_mod(&self) -> Option<&TimelessModOption> {
        let id = self.selected_mod_id.as_deref()?;
        self.catalog
            .as_ref()?
            .searchable_mods
            .iter()
            .find(|m| m.id == id)
    }

    pub(super) fn sync_catalog_selects(&mut self, cx: &mut App) {
        let Some(catalog) = self.catalog.clone() else {
            return;
        };
        self.jewel_ids = catalog.jewel_types.iter().map(|j| j.id).collect();
        let jewel_entries = catalog
            .jewel_types
            .iter()
            .map(|j| SelectEntry::option(j.name.clone()))
            .collect();
        let jewel_ix = self.jewel_ids.iter().position(|&id| id == self.jewel_type);
        set_select(&self.jewel_select, jewel_entries, jewel_ix, cx);

        let conqs = self
            .current_jewel()
            .map_or_default(|j| j.conquerors.clone());
        let active_conq = self.current_conqueror().map(|c| c.name.clone());
        self.conqueror_names = conqs.iter().map(|c| c.name.clone()).collect();
        let conq_entries = conqs
            .iter()
            .map(|c| SelectEntry::option(c.variant_text.clone()))
            .collect();
        let conq_ix = active_conq
            .as_deref()
            .and_then(|name| self.conqueror_names.iter().position(|n| n == name));
        set_select(&self.conqueror_select, conq_entries, conq_ix, cx);

        let active_socket = self.current_socket().map(|s| s.node_id);
        self.socket_ids = catalog.sockets.iter().map(|s| s.node_id).collect();
        let socket_entries = catalog
            .sockets
            .iter()
            .map(|s| SelectEntry::option(socket_label(s)))
            .collect();
        let sock_ix =
            active_socket.and_then(|id| self.socket_ids.iter().position(|&sid| sid == id));
        set_select(&self.socket_select, socket_entries, sock_ix, cx);

        let mut outcomes: Vec<&TimelessModOption> = catalog
            .searchable_mods
            .iter()
            .filter(|m| is_ascendancy_outcome(&m.id))
            .collect();
        outcomes.sort_by(|a, b| a.name.cmp(&b.name));
        let (out_ids, out_entries) = build_mod_entries("Any", outcomes.into_iter());
        let current_outcome = ascendancy_outcome(self.desired_text());
        let out_ix = out_ids
            .iter()
            .position(|id| *id == current_outcome)
            .or(Some(0));
        self.outcome_ids = out_ids;
        set_select(&self.outcome_select, out_entries, out_ix, cx);

        let regular = catalog
            .searchable_mods
            .iter()
            .filter(|m| !is_ascendancy_outcome(&m.id));
        let (node_ids, node_entries) = build_mod_entries("...", regular);
        self.node_ids = node_ids;
        self.selected_mod_id = None;
        set_select(&self.node_select, node_entries, Some(0), cx);
        self.sync_form_disabled(cx);
    }

    pub(super) fn set_op_pending(&mut self, pending: Option<PendingOp>, cx: &mut App) {
        self.op_pending = pending;
        self.sync_form_disabled(cx);
    }

    /// Disables every request input while a search or seed apply runs, so the results always
    /// belong to the filters on screen. The secondary weight also stays disabled for a node with
    /// one stat.
    pub(super) fn sync_form_disabled(&self, cx: &mut App) {
        let pending = self.op_pending.is_some();
        for select in [
            &self.jewel_select,
            &self.conqueror_select,
            &self.socket_select,
            &self.outcome_select,
            &self.devotion1_select,
            &self.devotion2_select,
            &self.node_select,
            &self.fallback_select,
        ] {
            select.update(cx, |select, cx| select.set_disabled(pending, cx));
        }
        for slider in [
            &self.distance_slider,
            &self.primary_slider,
            &self.minimum_slider,
        ] {
            slider.update(cx, |slider, cx| slider.set_disabled(pending, cx));
        }
        let one_stat = self.selected_mod().is_some_and(|m| !has_second_stat(m));
        self.secondary_slider.update(cx, |slider, cx| {
            slider.set_disabled(pending || one_stat, cx);
        });
        self.total_min_input
            .update(cx, |input, cx| input.set_disabled(pending, cx));
        self.list_input
            .update(cx, |input, cx| input.set_disabled(pending, cx));
    }
}

fn set_select(
    select: &Entity<Select>,
    entries: Vec<SelectEntry>,
    selected: Option<usize>,
    cx: &mut App,
) {
    select.update(cx, |s, cx| {
        s.set_entries(entries, cx);
        s.set_selected(selected, cx);
    });
}

fn build_mod_entries<'a>(
    placeholder: &str,
    mods: impl Iterator<Item = &'a TimelessModOption>,
) -> (Vec<Option<String>>, Vec<SelectEntry>) {
    let mut ids = vec![None];
    let mut entries = vec![SelectEntry::option(placeholder)];
    for m in mods {
        ids.push(Some(m.id.clone()));
        let mut opt = SelectOption::new(m.name.clone());
        if !m.stat_lines.is_empty() {
            opt = opt.tooltip(m.stat_lines.join("\n"));
        }
        entries.push(SelectEntry::Option(opt));
    }
    (ids, entries)
}

fn socket_label(socket: &TimelessSocketOption) -> String {
    let mut parts = vec![
        socket.label.clone(),
        if socket.allocated {
            "allocated".to_owned()
        } else {
            "unallocated".to_owned()
        },
        format!(
            "{}/{} notables allocated",
            socket.allocated_notables_in_radius, socket.notables_in_radius
        ),
    ];
    if let Some(jewel) = &socket.current_jewel {
        parts.push(jewel.clone());
    }
    parts.join(" · ")
}

const fn default_timeless_view() -> TimelessFinderView {
    TimelessFinderView {
        jewel_type: None,
        conqueror: None,
        socket: None,
        devotion_variant1: 1,
        devotion_variant2: 1,
        fallback_weight_mode: None,
        search_list: None,
        search_list_fallback: None,
        socket_filter: false,
        socket_filter_distance: 0,
        socket_allocate: false,
    }
}
