//! The node power: how much each passive adds to a stat. While it is on, the tree shows it as a
//! heat map and the panel lists the best passives. The calculation of a real build takes up to two
//! seconds and repeats after each edit, so it runs only while the node power is on.

use gpui::{App, Context, Entity, Subscription, Window, prelude::*};
use pob_build::{CancelToken, NodePowerRequest, NodePowerResult, PowerMetric};
use pob_core::Game;
use pob_tree_model::layout::TreeGraph;
use pob_tree_model::overlay::PowerHeatmap;
use rubigo::{Select, SelectEntry, SelectEvent, TextInput, TextInputEvent};

use super::power_stats::{PowerStatOption, power_stat_options};
use crate::session::{CancelableTask, SessionController};

/// The stat until the user picks one: Full DPS, or the damage of the main skill in a
/// build without skills in Full DPS.
const DAMAGE_STAT: &str = "FullDPS";

/// The stats that have a button, with their labels.
pub(super) const STAT_PICKS: [(&str, &str); 3] = [
    ("Damage", DAMAGE_STAT),
    ("Hit pool", "TotalEHP"),
    ("Life", "Life"),
];

fn damage_metric() -> PowerMetric {
    PowerMetric::Stat(DAMAGE_STAT.to_owned())
}

/// The position of the damage in the stats of the select.
fn damage_index(options: &[PowerStatOption]) -> Option<usize> {
    let damage = damage_metric();
    options.iter().position(|option| option.metric == damage)
}

/// Search depth setting for node power calculation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PowerDepth {
    /// Search every reachable node (`max_depth: None`).
    All,
    /// Preset depth (`5`, `10`, `15`).
    Preset(u32),
    /// User-entered custom depth.
    Custom(u32),
}

impl PowerDepth {
    /// Default depth for `game` (`All` in `PoE` 1, `5` in `PoE` 2).
    #[must_use]
    pub(crate) const fn default_for(game: Game) -> Self {
        match game {
            Game::Poe1 => Self::All,
            Game::Poe2 => Self::Preset(5),
        }
    }

    /// `max_depth` argument passed to `compute_node_power`.
    #[must_use]
    pub(crate) const fn limit(self) -> Option<u32> {
        match self {
            Self::All => None,
            Self::Preset(d) | Self::Custom(d) => Some(d),
        }
    }

    const fn dropdown_index(self) -> usize {
        match self {
            Self::All => 0,
            Self::Preset(5) => 1,
            Self::Preset(10) => 2,
            Self::Preset(15) => 3,
            Self::Preset(_) | Self::Custom(_) => 4,
        }
    }

    const fn from_dropdown(index: usize) -> Self {
        match index {
            0 => Self::All,
            1 => Self::Preset(5),
            2 => Self::Preset(10),
            3 => Self::Preset(15),
            _ => Self::Custom(0),
        }
    }
}

/// Key identifying a node power computation request to drop stale responses.
#[derive(Debug, Clone, PartialEq, Eq)]
struct PowerKey {
    generation: u64,
    revision: u64,
    alloc_mode: u32,
    request: NodePowerRequest,
}

/// State and controls of the node power heatmap.
pub(crate) struct NodePowerState {
    game: Game,
    /// Whether the user turned the node power on.
    shown: bool,
    pub(super) depth: PowerDepth,
    metric: PowerMetric,
    loading: bool,
    error: Option<String>,
    /// The last result. It stays while the next result of an edited build calculates.
    result: Option<NodePowerResult>,
    /// Counts the results, so that the list knows when to build its rows again.
    result_count: u64,
    /// The heatmap of the last result. It stays while the next result of an edited build
    /// calculates, so that the tree does not flash.
    heatmap: Option<PowerHeatmap>,
    key: Option<PowerKey>,
    task: Option<CancelableTask>,
    stat_options: Vec<PowerStatOption>,
    pub(super) depth_select: Entity<Select>,
    pub(super) custom_depth_input: Entity<TextInput>,
    pub(super) stat_select: Entity<Select>,
    _subscriptions: Vec<Subscription>,
}

impl NodePowerState {
    /// Creates node power controls for `game`.
    pub(crate) fn new<V: 'static>(
        game: Game,
        window: &mut Window,
        access: fn(&mut V) -> &mut Self,
        on_changed: fn(&mut V, &mut Context<V>),
        cx: &mut Context<V>,
    ) -> Self {
        let depth = PowerDepth::default_for(game);
        let depth_entries = vec![
            SelectEntry::option("All"),
            SelectEntry::option("5"),
            SelectEntry::option("10"),
            SelectEntry::option("15"),
            SelectEntry::option("Custom"),
        ];
        let depth_select = cx.new(|cx| {
            Select::new("node-power-depth", depth_entries, cx)
                .aria_label("Node power depth")
                .selected(Some(depth.dropdown_index()))
        });
        let custom_depth_input = cx.new(|cx| {
            let mut input = TextInput::new(window, cx);
            input.set_text("0", cx);
            input
        });
        let stat_options = power_stat_options(game);
        let stat_entries = stat_options
            .iter()
            .map(|opt| SelectEntry::option(opt.label.clone()))
            .collect();
        let stat_select = cx.new(|cx| {
            Select::new("node-power-stat", stat_entries, cx)
                .aria_label("Node power stat")
                .selected(damage_index(&stat_options))
        });

        let subscriptions = wire_power_subscriptions(
            &depth_select,
            &custom_depth_input,
            &stat_select,
            access,
            on_changed,
            cx,
        );

        Self {
            game,
            shown: false,
            depth,
            metric: damage_metric(),
            loading: false,
            error: None,
            result: None,
            result_count: 0,
            heatmap: None,
            key: None,
            task: None,
            stat_options,
            depth_select,
            custom_depth_input,
            stat_select,
            _subscriptions: subscriptions,
        }
    }

    /// Whether the node power is on.
    #[must_use]
    pub(crate) const fn shown(&self) -> bool {
        self.shown
    }

    /// The number of the last result. Another number means other results.
    #[must_use]
    pub(crate) const fn result_count(&self) -> u64 {
        self.result_count
    }

    #[must_use]
    pub(crate) const fn loading(&self) -> bool {
        self.loading
    }

    #[must_use]
    pub(crate) fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    #[must_use]
    pub(crate) const fn metric(&self) -> &PowerMetric {
        &self.metric
    }

    #[must_use]
    pub(crate) const fn result(&self) -> Option<&NodePowerResult> {
        self.result.as_ref()
    }

    #[must_use]
    pub(crate) const fn heatmap(&self) -> Option<&PowerHeatmap> {
        self.heatmap.as_ref()
    }

    /// Updates the heatmap from the last result, on the tree as the build shows it.
    pub(crate) fn sync_heatmap(&mut self, graph: &TreeGraph) {
        if !self.shown {
            self.heatmap = None;
        } else if let Some(result) = self.result.as_ref().filter(|_| !self.loading) {
            self.heatmap = Some(PowerHeatmap::new(result, graph));
        }
    }

    /// Resets depth and stat list when the active game changes.
    pub(crate) fn sync_game(&mut self, game: Game, cx: &mut App) {
        if self.game == game {
            return;
        }
        self.game = game;
        self.depth = PowerDepth::default_for(game);
        self.metric = damage_metric();
        self.stat_options = power_stat_options(game);
        let entries = self
            .stat_options
            .iter()
            .map(|opt| SelectEntry::option(opt.label.clone()))
            .collect();
        let selected = damage_index(&self.stat_options);
        self.depth_select.update(cx, |select, cx| {
            select.set_selected(Some(self.depth.dropdown_index()), cx);
        });
        self.stat_select.update(cx, |select, cx| {
            select.set_entries(entries, cx);
            select.set_selected(selected, cx);
        });
        self.clear_result();
    }

    /// Turns the node power on or off.
    pub(crate) const fn set_shown(&mut self, shown: bool) {
        self.shown = shown;
    }

    /// Selects `metric`, if the game has it.
    pub(crate) fn select_metric(&mut self, metric: PowerMetric, cx: &mut App) {
        if let Some(ix) = self.stat_options.iter().position(|o| o.metric == metric) {
            self.metric = metric;
            self.stat_select
                .update(cx, |select, cx| select.set_selected(Some(ix), cx));
        }
    }

    /// Marks the result as one of an older revision of the build, as an edit does.
    #[cfg(test)]
    pub(crate) fn expire_result(&mut self) {
        if let Some(key) = &mut self.key {
            key.revision = key.revision.wrapping_sub(1);
        }
    }

    fn clear_result(&mut self) {
        self.key = None;
        self.task = None;
        self.loading = false;
        self.error = None;
        self.result = None;
        self.heatmap = None;
    }

    /// Ensures the node power result matches the current build, alloc mode, depth, and metric.
    pub(crate) fn refresh<V: 'static>(
        &mut self,
        session: &Entity<SessionController>,
        alloc_mode: u32,
        access: fn(&mut V) -> &mut Self,
        on_done: fn(&mut V, &mut Context<V>),
        cx: &mut Context<V>,
    ) {
        let session_ref = session.read(cx);
        let Some(build) = session_ref.build() else {
            self.clear_result();
            return;
        };
        if !self.shown || !build.evaluated {
            self.clear_result();
            return;
        }
        let request = NodePowerRequest {
            metric: self.metric.clone(),
            max_depth: self.depth.limit(),
            weapon_set: alloc_mode,
        };
        let next_key = PowerKey {
            generation: session_ref.build_generation(),
            revision: session_ref.build_revision(),
            alloc_mode,
            request: request.clone(),
        };
        if self.key.as_ref() == Some(&next_key) {
            return;
        }
        let same_request = self.key.as_ref().is_some_and(|key| {
            key.generation == next_key.generation && key.request == next_key.request
        });
        if !same_request {
            self.heatmap = None;
            self.result = None;
        }
        self.key = Some(next_key.clone());
        self.loading = true;
        self.error = None;
        let cancel = CancelToken::new();
        let token = cancel.clone();
        let query = session_ref.query(
            move |session| session.compute_node_power(&request, &token),
            cx,
        );
        let task = cx.spawn(async move |this, cx| {
            let computed = query.await;
            let _ = this.update(cx, |view, cx| {
                let state = access(view);
                if state.key.as_ref() != Some(&next_key) {
                    return;
                }
                state.loading = false;
                state.result_count += 1;
                match computed {
                    Ok(result) => {
                        state.result = Some(result);
                        state.error = None;
                    }
                    Err(err) => {
                        state.result = None;
                        state.heatmap = None;
                        state.error = Some(err.to_string());
                    }
                }
                on_done(view, cx);
            });
        });
        self.task = Some(CancelableTask::new(cancel, task));
    }

    /// The cancel token of the running calculation.
    #[cfg(test)]
    pub(crate) fn running_cancel_token(&self) -> Option<CancelToken> {
        self.task.as_ref().map(|task| task.cancel_token().clone())
    }
}

fn wire_power_subscriptions<V: 'static>(
    depth_select: &Entity<Select>,
    custom_depth_input: &Entity<TextInput>,
    stat_select: &Entity<Select>,
    access: fn(&mut V) -> &mut NodePowerState,
    on_changed: fn(&mut V, &mut Context<V>),
    cx: &mut Context<V>,
) -> Vec<Subscription> {
    let sub_depth = cx.subscribe(depth_select, move |view, _, event, cx| {
        let SelectEvent::Change(index) = *event else {
            return;
        };
        let state = access(view);
        state.depth = PowerDepth::from_dropdown(index);
        if let PowerDepth::Custom(d) = state.depth {
            state
                .custom_depth_input
                .update(cx, |input, cx| input.set_text(d.to_string(), cx));
        }
        on_changed(view, cx);
    });
    let sub_custom = cx.subscribe(custom_depth_input, move |view, input, event, cx| {
        if *event != TextInputEvent::Change {
            return;
        }
        let raw = input.read(cx).text().to_string();
        let digits: String = raw.chars().filter(char::is_ascii_digit).collect();
        let parsed = digits.parse::<u32>().unwrap_or(0);
        if digits != raw {
            input.update(cx, |field, cx| field.set_text(parsed.to_string(), cx));
        }
        let state = access(view);
        if matches!(state.depth, PowerDepth::Custom(_)) {
            state.depth = PowerDepth::Custom(parsed);
            on_changed(view, cx);
        }
    });
    let sub_stat = cx.subscribe(stat_select, move |view, _, event, cx| {
        let SelectEvent::Change(index) = *event else {
            return;
        };
        let state = access(view);
        if let Some(opt) = state.stat_options.get(index) {
            state.metric = opt.metric.clone();
            on_changed(view, cx);
        }
    });
    vec![sub_depth, sub_custom, sub_stat]
}
