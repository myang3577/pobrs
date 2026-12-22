//! The Calcs tab: the `View Skill Details` card and the calculation sections in upstream's
//! columns, with a Lua pattern search, pop-out overlays, and cell breakdowns
//! (`CalcsTab.lua`, `CalcSectionControl.lua`, `CalcBreakdownControl.lua`).

pub(crate) mod card;
pub(crate) mod cells;
pub(crate) mod details;
pub(crate) mod details_card;
mod grid;
pub(crate) mod inspection;
mod overlays;
pub(crate) mod popup;
mod switcher;

use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, Render, ScrollHandle,
    Subscription, Window, div, prelude::*,
};
use pob_build::MonsterLibrary;
use pob_core::Game;
use pob_format::search::SearchQuery;
use pob_session::settings::view_state::{CalcsSkillView, ViewStateChange};
use pob_session::views::calcs_tab::{CalcsOptions, CalcsSelection, clamped_group_index};
use rubigo::{Select, TextInput, TextInputEvent};

pub use overlays::CalcsOverlays;
pub use popup::bind_keys;

use cells::CellFocus;
use details::{GroupSummary, SkillDetails};
use details_card::GroupTooltip;
use grid::GridMeasure;
use inspection::{CalcsSource, InspectQuery, Inspection};
use popup::JumpToPassiveNode;
use switcher::StatFlash;

use crate::session::SessionController;
use crate::widgets::breakdown::art::BreakdownArt;

/// Most characters of the search (`CalcsTab.lua:41`).
const SEARCH_MAX_LENGTH: usize = 100;

/// A request to open a monster library from the Calcs tab.
pub(crate) struct OpenMonsterLibrary(pub(crate) MonsterLibrary);

/// A request to switch to the Tree tab and focus the clicked passive node
/// (`CalcBreakdownControl.lua:797`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct JumpToNode(pub(crate) u32);

/// The Calcs tab view.
pub struct CalcsTab {
    session: Entity<SessionController>,
    overlays: Entity<CalcsOverlays>,
    search: Entity<TextInput>,
    search_hovered: bool,
    options: CalcsOptions,
    selection: Option<CalcsSelection>,
    details_collapsed: Option<bool>,
    generation: Option<u64>,
    art_game: Option<Game>,
    sent_skill: Option<CalcsSkillView>,
    query: Option<InspectQuery>,
    inspection: Inspection,
    focus: CellFocus,
    details: SkillDetails,
    group_tooltip: GroupTooltip,
    grid: GridMeasure,
    scroll: ScrollHandle,
    /// The keyboard focus of the grid, whose page keys scroll it.
    scroll_focus: FocusHandle,
    /// The stat that the quick switcher went to, while it is outlined.
    flash: Option<StatFlash>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<OpenMonsterLibrary> for CalcsTab {}
impl EventEmitter<JumpToNode> for CalcsTab {}

impl CalcsTab {
    /// Creates the tab for the build of `session`. Popped-out sections go to `overlays`.
    pub fn new(
        session: Entity<SessionController>,
        overlays: Entity<CalcsOverlays>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = cx.new(|cx| TextInput::search(window, cx).compact());
        let (details, mut subscriptions) =
            SkillDetails::new("calcs", "Calculation Mode", window, cx);
        subscriptions.push(cx.observe(&session, |tab, _, cx| tab.sync(cx)));
        subscriptions.push(cx.observe(&overlays, |_, _, cx| cx.notify()));
        subscriptions.push(cx.subscribe(&search, |_, input, event, cx| {
            if *event == TextInputEvent::Change {
                Self::limit_search(&input, cx);
                cx.notify();
            }
        }));
        let focus = CellFocus::new(session.clone(), cx, |tab| &mut tab.focus);
        subscriptions.push(
            cx.subscribe(focus.popup(), |_, _, event: &JumpToPassiveNode, cx| {
                cx.emit(JumpToNode(event.0));
            }),
        );
        let mut tab = Self {
            session,
            overlays,
            search,
            search_hovered: false,
            options: CalcsOptions::default(),
            selection: None,
            details_collapsed: None,
            generation: None,
            art_game: None,
            sent_skill: None,
            query: None,
            inspection: Inspection::default(),
            focus,
            details,
            group_tooltip: GroupTooltip::default(),
            grid: GridMeasure::default(),
            scroll: ScrollHandle::new(),
            scroll_focus: cx.focus_handle(),
            flash: None,
            _subscriptions: subscriptions,
        };
        tab.sync(cx);
        tab
    }

    /// The overlays of the popped-out sections, which every tab shows.
    #[must_use]
    pub const fn overlays(&self) -> &Entity<CalcsOverlays> {
        &self.overlays
    }

    /// The search field.
    #[must_use]
    pub const fn search(&self) -> &Entity<TextInput> {
        &self.search
    }

    /// The Socket Group list.
    #[must_use]
    pub const fn socket_group(&self) -> &Entity<Select> {
        &self.details.group
    }

    /// The Active Skill list.
    #[must_use]
    pub const fn active_skill(&self) -> &Entity<Select> {
        &self.details.active_skill
    }

    /// The Calculation Mode list.
    #[must_use]
    pub const fn calc_mode(&self) -> &Entity<Select> {
        &self.details.mode
    }

    /// The options of the tab.
    #[must_use]
    pub const fn options(&self) -> CalcsOptions {
        self.options
    }

    /// The pinned cell, if any.
    #[must_use]
    pub fn pinned_cell(&self) -> Option<&str> {
        self.focus.pinned()
    }

    /// Whether the breakdown of a cell shows.
    #[must_use]
    pub fn shows_breakdown(&self, cx: &App) -> bool {
        self.focus.popup().read(cx).breakdown().is_some()
    }

    /// Focuses the search and selects its text (Ctrl+F or Cmd+F).
    pub fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let handle = self.search.focus_handle(cx);
        window.focus(&handle, cx);
    }

    /// The query of the search.
    fn search_query(&self, cx: &App) -> SearchQuery {
        SearchQuery::parse(self.search.read(cx).text())
    }

    fn limit_search(input: &Entity<TextInput>, cx: &mut Context<Self>) {
        let text = input.read(cx).text().to_string();
        if text.chars().count() > SEARCH_MAX_LENGTH {
            let limited: String = text.chars().take(SEARCH_MAX_LENGTH).collect();
            input.update(cx, |input, cx| input.set_text(limited, cx));
        }
    }

    fn clear_search(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |input, cx| input.set_text("", cx));
        let handle = self.search.focus_handle(cx);
        window.focus(&handle, cx);
    }

    /// The 0-based skill group that the tab shows: the picked group, else the main group.
    fn group_index(&self, cx: &App) -> Option<usize> {
        let build = self.session.read(cx).build()?;
        self.selection.as_ref().map_or_else(
            || clamped_group_index(build, build.main_socket_group),
            |selection| Some(selection.group_index()),
        )
    }

    /// Whether the minion list of the shown skill names item sets.
    fn minion_uses_item_sets(&self, cx: &App) -> bool {
        let Some(build) = self.session.read(cx).build() else {
            return false;
        };
        self.inspection
            .inspected(self.query.as_ref(), build)
            .choices
            .and_then(|choices| choices.minion.as_ref())
            .is_some_and(|minion| minion.source == pob_build::MinionSource::ItemSets)
    }

    fn details_collapsed(&self, cx: &App) -> bool {
        self.details_collapsed.unwrap_or_else(|| {
            self.session
                .read(cx)
                .build()
                .is_some_and(|build| build.view_state.calcs.skill_select_collapsed)
        })
    }

    fn collapse_details(&mut self, collapsed: bool, cx: &mut Context<Self>) {
        self.details_collapsed = Some(collapsed);
        let change = ViewStateChange::CalcsSection {
            id: "SkillSelect".to_owned(),
            subsection: "ViewSkillDetails".to_owned(),
            collapsed,
        };
        self.session
            .update(cx, |session, cx| session.set_view_state(change, cx));
        cx.notify();
    }

    /// Shows the group at `index` without changing the build.
    fn show_group(&mut self, index: usize, cx: &mut Context<Self>) {
        let selection = self
            .session
            .read(cx)
            .build()
            .and_then(|build| CalcsSelection::new(build, index));
        if selection.is_some() {
            self.selection = selection;
            self.sync(cx);
        }
    }

    fn set_options(&mut self, options: CalcsOptions, cx: &mut Context<Self>) {
        if self.options != options {
            self.options = options;
            self.sync(cx);
        }
    }

    /// Takes a new build: its saved group and options, and no open breakdown.
    fn reset_for_build(&mut self, cx: &mut Context<Self>) {
        let Some(build) = self.session.read(cx).build() else {
            return;
        };
        self.selection = clamped_group_index(build, build.view_state.calcs.skill_number)
            .and_then(|index| CalcsSelection::new(build, index));
        self.options = CalcsOptions::saved(build);
        self.details_collapsed = None;
        self.sent_skill = None;
        self.focus.dismiss(cx);
    }

    /// Keeps the group and the options of the tab in the build, so that a save writes them.
    fn save_skill(&mut self, cx: &mut Context<Self>) {
        let Some(group_index) = self.group_index(cx) else {
            return;
        };
        let Some(saved) = self
            .session
            .read(cx)
            .build()
            .map(|b| b.view_state.calcs.clone())
        else {
            return;
        };
        let next = CalcsSkillView {
            skill_number: u32::try_from(group_index + 1).unwrap_or(1),
            buff_mode: self.options.mode,
            show_minion: self.options.show_minion,
            skill_select_collapsed: saved.skill_select_collapsed,
        };
        let same = next.skill_number == saved.skill_number
            && next.buff_mode == saved.buff_mode
            && next.show_minion == saved.show_minion;
        if same || self.sent_skill.as_ref() == Some(&next) {
            return;
        }
        self.sent_skill = Some(next.clone());
        self.session.update(cx, |session, cx| {
            session.set_view_state(ViewStateChange::CalcsSkill(next), cx);
        });
    }

    fn sync(&mut self, cx: &mut Context<Self>) {
        let (generation, revision, game, evaluated) = {
            let session = self.session.read(cx);
            let Some(build) = session.build() else {
                cx.notify();
                return;
            };
            (
                session.build_generation(),
                session.build_revision(),
                build.game,
                build.evaluated,
            )
        };
        if self.generation != Some(generation) {
            self.generation = Some(generation);
            self.reset_for_build(cx);
        }
        if self.art_game != Some(game) {
            self.art_game = Some(game);
            let art = BreakdownArt::of_game(self.session.read(cx).build_session(), game);
            self.focus.set_art(art, cx);
        }
        let still_valid = self.selection.as_ref().is_none_or(|selection| {
            self.session
                .read(cx)
                .build()
                .is_some_and(|build| selection.is_valid(build))
        });
        if !still_valid {
            self.selection = None;
        }
        self.save_skill(cx);
        let group_index = self.group_index(cx);
        self.query = evaluated.then(|| InspectQuery {
            source: CalcsSource::Active,
            target: self.options.target(group_index),
            revision,
        });
        let session = self.session.clone();
        let query = self.query.clone();
        self.inspection.request(
            &session,
            query.clone(),
            cx,
            |tab| &mut tab.inspection,
            Self::after_inspection,
        );
        self.focus.set_query(query, cx, |tab| &mut tab.focus);
        self.after_inspection(cx);
    }

    /// Shows the calculation in the controls and the overlays.
    fn after_inspection(&mut self, cx: &mut Context<Self>) {
        let group_index = self.group_index(cx);
        let session = self.session.clone();
        let session = session.read(cx);
        let Some(build) = session.build() else {
            return;
        };
        let inspected = self.inspection.inspected(self.query.as_ref(), build);
        let choices = inspected.choices.cloned();
        let sections = inspected.sections.to_vec();
        let target = self.options.target(group_index);
        let groups = GroupSummary::of(build, group_index);
        self.details
            .sync(&groups, choices.as_ref(), self.options, cx);
        self.overlays
            .update(cx, |overlays, cx| overlays.sync(&sections, target, cx));
        cx.notify();
    }
}

impl Render for CalcsTab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("calcs-tab")
            .flex()
            .flex_col()
            .flex_1()
            .size_full()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .child(self.render_grid(window, cx))
            .child(self.focus.popup().clone())
    }
}
