//! The skill header of one build of the Calcs comparison (`DrawCalcsSkillHeader`): its socket
//! group, the choices of its skill, and the calculation mode. Each build calculates with its own
//! choices, starting at the group and the options that its Calcs tab saved.

use gpui::{
    AnyElement, App, Context, Div, Entity, EventEmitter, IntoElement, Render, Subscription, Window,
    div, prelude::*, px,
};
use pob_build::{MinionSource, SkillChoicesUpdate};
use pob_core::{CalcMode, Game};
use pob_session::BuildView;
use pob_session::views::calcs_tab::{CalcsOptions, CalcsSelection, clamped_group_index};
use pob_session::views::compare::calcs::{SkillHeaderLabels, compared_calcs_edit};
use rubigo::{Checkbox, Theme};

use super::super::ComparedBuilds;
use super::super::layout::build_name;
use crate::session::SessionController;
use crate::tabs::calcs::card::{LABEL_COLUMN_WIDTH, row_label};
use crate::tabs::calcs::details::{GroupSummary, SkillDetails, SkillDetailsHost, shows_stat_sets};
use crate::tabs::calcs::details_card::{SHOW_MINION_HELP, count_box, detail_row};
use crate::tabs::calcs::inspection::{
    CalcsSource, InspectQuery, InspectStatus, Inspected, Inspection,
};
use crate::widgets::{colors, form};

/// Which build a side shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Side {
    /// The active build.
    Primary,
    /// The shown compared build.
    Compared,
}

impl Side {
    /// Both sides, the active build first.
    pub(super) const BOTH: [Self; 2] = [Self::Primary, Self::Compared];

    /// The accessible name of the side.
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Primary => "Your build",
            Self::Compared => "Compared build",
        }
    }

    pub(super) const fn prefix(self) -> &'static str {
        match self {
            Self::Primary => "compare-calcs-primary",
            Self::Compared => "compare-calcs-compared",
        }
    }
}

/// Emitted when the calculation of the side changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct SideChanged;

/// One build of the Calcs comparison.
pub(in crate::tabs::compare) struct CalcsSide {
    side: Side,
    model: Entity<ComparedBuilds>,
    session: Entity<SessionController>,
    active: bool,
    /// What the shown choices belong to: the active build generation or the compared position.
    started: Option<(u64, Option<usize>)>,
    selection: Option<CalcsSelection>,
    options: Option<CalcsOptions>,
    query: Option<InspectQuery>,
    inspection: Inspection,
    pub(in crate::tabs::compare) details: SkillDetails,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<SideChanged> for CalcsSide {}

impl CalcsSide {
    pub(super) fn new(
        side: Side,
        model: Entity<ComparedBuilds>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let session = model.read(cx).session().clone();
        let (details, mut subscriptions) =
            SkillDetails::new(side.prefix(), "Calc Mode", window, cx);
        subscriptions.push(cx.observe(&session, |side, _, cx| side.sync(cx)));
        subscriptions.push(cx.observe(&model, |side, _, cx| side.sync(cx)));
        Self {
            side,
            model,
            session,
            active: false,
            started: None,
            selection: None,
            options: None,
            query: None,
            inspection: Inspection::default(),
            details,
            _subscriptions: subscriptions,
        }
    }

    /// Sets whether the side shows. Only a shown side calculates its build.
    pub(super) fn set_active(&mut self, active: bool, cx: &mut Context<Self>) {
        self.active = active;
        self.sync(cx);
    }

    /// The build of the side.
    pub(in crate::tabs::compare) fn build<'a>(&self, cx: &'a App) -> Option<&'a BuildView> {
        match self.side {
            Side::Primary => self.session.read(cx).build(),
            Side::Compared => self.model.read(cx).compared(),
        }
    }

    /// The name of the build of the side.
    pub(super) fn label(&self, cx: &App) -> String {
        match self.side {
            Side::Primary => self.model.read(cx).primary_label(cx),
            Side::Compared => self
                .model
                .read(cx)
                .active_label()
                .map_or_default(str::to_owned),
        }
    }

    /// What the side calculates. `None` without a calculated build.
    pub(in crate::tabs::compare) const fn query(&self) -> Option<&InspectQuery> {
        self.query.as_ref()
    }

    /// The calculation of the side, or what shows while it loads.
    pub(super) fn inspected<'a>(&'a self, cx: &'a App) -> Option<Inspected<'a>> {
        let build = self.build(cx)?;
        Some(self.inspection.inspected(self.query.as_ref(), build))
    }

    /// Whether the calculation of the current query came.
    pub(super) fn is_loaded(&self) -> bool {
        self.inspection.status(self.query.as_ref()) != InspectStatus::Loading
    }

    fn source(&self, cx: &App) -> Option<CalcsSource> {
        match self.side {
            Side::Primary => Some(CalcsSource::Active),
            Side::Compared => self.model.read(cx).active().map(CalcsSource::Compared),
        }
    }

    fn revision(&self, cx: &App) -> u64 {
        match self.side {
            Side::Primary => self.session.read(cx).build_revision(),
            Side::Compared => self.model.read(cx).revision(),
        }
    }

    /// The build the choices belong to: a new active build or another compared build starts over.
    fn start_key(&self, cx: &App) -> (u64, Option<usize>) {
        match self.side {
            Side::Primary => (self.session.read(cx).build_generation(), None),
            Side::Compared => (0, self.model.read(cx).active()),
        }
    }

    fn options(&self, build: &BuildView) -> CalcsOptions {
        self.options.unwrap_or_else(|| CalcsOptions::saved(build))
    }

    /// The 0-based group that the side shows: the picked group, else the main group.
    fn group_index(&self, build: &BuildView) -> Option<usize> {
        self.selection.as_ref().map_or_else(
            || clamped_group_index(build, build.main_socket_group),
            |selection| Some(selection.group_index()),
        )
    }

    fn sync(&mut self, cx: &mut Context<Self>) {
        if !self.active {
            return;
        }
        let key = self.start_key(cx);
        let Some(build) = self.build(cx).cloned() else {
            self.query = None;
            cx.notify();
            return;
        };
        if self.started != Some(key) {
            self.started = Some(key);
            self.options = None;
            self.selection = clamped_group_index(&build, build.view_state.calcs.skill_number)
                .and_then(|index| CalcsSelection::new(&build, index));
        }
        if self
            .selection
            .as_ref()
            .is_some_and(|selection| !selection.is_valid(&build))
        {
            self.selection = None;
        }
        let options = self.options(&build);
        let group_index = self.group_index(&build);
        self.query = self
            .source(cx)
            .filter(|_| build.evaluated)
            .map(|source| InspectQuery {
                source,
                target: options.target(group_index),
                revision: self.revision(cx),
            });
        let session = self.session.clone();
        let query = self.query.clone();
        self.inspection.request(
            &session,
            query,
            cx,
            |side| &mut side.inspection,
            Self::loaded,
        );
        self.loaded(cx);
    }

    fn loaded(&mut self, cx: &mut Context<Self>) {
        let Some(build) = self.build(cx).cloned() else {
            return;
        };
        let group_index = self.group_index(&build);
        let options = self.options(&build);
        let choices = self
            .inspection
            .inspected(self.query.as_ref(), &build)
            .choices
            .cloned();
        let groups = GroupSummary::of(&build, group_index);
        self.details.sync(&groups, choices.as_ref(), options, cx);
        cx.emit(SideChanged);
        cx.notify();
    }

    fn set_options(&mut self, options: CalcsOptions, cx: &mut Context<Self>) {
        self.options = Some(options);
        self.sync(cx);
    }
}

impl SkillDetailsHost for CalcsSide {
    fn pick_group(&mut self, index: usize, cx: &mut Context<Self>) {
        let selection = self
            .build(cx)
            .and_then(|build| CalcsSelection::new(build, index));
        if selection.is_some() {
            self.selection = selection;
            self.sync(cx);
        }
    }

    fn edit_skill(
        &mut self,
        active_skill: Option<u32>,
        update: SkillChoicesUpdate,
        cx: &mut Context<Self>,
    ) {
        let Some(group_index) = self.build(cx).and_then(|build| self.group_index(build)) else {
            return;
        };
        match self.side {
            Side::Primary => self.session.update(cx, |session, cx| {
                session.run_edit(
                    move |session| {
                        session.update_calcs_skill_choices(group_index, active_skill, &update)
                    },
                    cx,
                );
            }),
            Side::Compared => {
                let edit = compared_calcs_edit(group_index, active_skill, update);
                self.model.update(cx, |model, cx| model.edit(edit, cx));
            }
        }
    }

    fn skill_details(&self) -> &SkillDetails {
        &self.details
    }

    fn minion_lists_item_sets(&self, cx: &App) -> bool {
        self.inspected(cx)
            .and_then(|inspected| inspected.choices)
            .and_then(|choices| choices.minion.as_ref())
            .is_some_and(|minion| minion.source == MinionSource::ItemSets)
    }

    fn set_mode(&mut self, mode: CalcMode, cx: &mut Context<Self>) {
        if let Some(build) = self.build(cx) {
            let options = CalcsOptions {
                mode,
                ..self.options(build)
            };
            self.set_options(options, cx);
        }
    }
}

/// A row of the skill header: its label, and the row.
type Row = (String, Div);

impl CalcsSide {
    /// The rows of the skill header, in the order of upstream.
    pub(in crate::tabs::compare) fn header_rows(&self, cx: &Context<Self>) -> Vec<Row> {
        let Some(build) = self.build(cx) else {
            return Vec::new();
        };
        let inspected = self.inspection.inspected(self.query.as_ref(), build);
        let mut rows = self.skill_rows(build, &inspected, cx);
        rows.extend(self.minion_rows(build, &inspected, cx));
        rows.push(Self::select_row("Calc Mode", &self.details.mode, 120.0, cx));
        rows
    }

    fn row(label: &str, value: impl IntoElement, cx: &App) -> Row {
        let muted = Theme::get(cx).colors.text_muted;
        let row = detail_row(row_label(label, muted, LABEL_COLUMN_WIDTH), value, false);
        (label.to_owned(), row)
    }

    fn select_row(label: &str, select: &Entity<rubigo::Select>, width: f32, cx: &App) -> Row {
        Self::row(
            label,
            div().w(px(width)).max_w_full().child(select.clone()),
            cx,
        )
    }

    fn skill_rows(&self, build: &BuildView, inspected: &Inspected<'_>, cx: &App) -> Vec<Row> {
        let labels = SkillHeaderLabels::of(build.game);
        let group_index = self.group_index(build);
        let mut rows = vec![Self::select_row(
            "Socket Group",
            &self.details.group,
            300.0,
            cx,
        )];
        if group_index.is_some_and(|index| index < build.skills.len()) {
            rows.push(Self::select_row(
                "Active Skill",
                &self.details.active_skill,
                300.0,
                cx,
            ));
        }
        let Some(choices) = inspected.choices.filter(|_| group_index.is_some()) else {
            return rows;
        };
        if shows_stat_sets(build.game, &choices.stat_sets) {
            rows.push(Self::select_row(
                "Stat Set",
                &self.details.stat_set,
                300.0,
                cx,
            ));
        }
        if choices.parts.len() > 1 {
            rows.push(Self::select_row(
                "Skill Part",
                &self.details.part,
                250.0,
                cx,
            ));
        }
        if choices.stages.is_some() {
            rows.push(Self::row(
                labels.stages,
                count_box(&self.details.stages),
                cx,
            ));
        }
        if let Some(mines) = labels.mines.filter(|_| choices.mines.is_some()) {
            rows.push(Self::row(mines, count_box(&self.details.mines), cx));
        }
        rows
    }

    fn minion_rows(
        &self,
        build: &BuildView,
        inspected: &Inspected<'_>,
        cx: &Context<Self>,
    ) -> Vec<Row> {
        let mut rows = Vec::new();
        if inspected.has_minion {
            let shown = self.options(build).show_minion;
            let id = format!("{}-show-minion", self.side.prefix());
            let check = Checkbox::new(id.clone(), "", shown)
                .aria_label("Show Minion Stats")
                .on_change(cx.listener(|side, checked: &bool, _, cx| {
                    if let Some(build) = side.build(cx) {
                        let options = CalcsOptions {
                            show_minion: *checked,
                            ..side.options(build)
                        };
                        side.set_options(options, cx);
                    }
                }));
            let help = form::with_tooltip(format!("{id}-help"), SHOW_MINION_HELP, check);
            rows.push(Self::row("Show Minion Stats", help, cx));
        }
        let minion = inspected
            .choices
            .filter(|_| self.group_index(build).is_some())
            .and_then(|choices| choices.minion.as_ref());
        let Some(minion) = minion else {
            return rows;
        };
        rows.push(Self::select_row("Minion", &self.details.minion, 160.0, cx));
        if !minion.skills.is_empty() {
            rows.push(Self::select_row(
                "Minion Skill",
                &self.details.minion_skill,
                200.0,
                cx,
            ));
        }
        if build.game == Game::Poe2 && !minion.stat_sets.is_empty() {
            rows.push(Self::select_row(
                "Minion Skill Stat Set",
                &self.details.minion_stat_set,
                200.0,
                cx,
            ));
        }
        rows
    }

    fn error(&self) -> Option<AnyElement> {
        match self.inspection.status(self.query.as_ref()) {
            InspectStatus::Failed(message) => Some(
                div()
                    .mt(px(14.))
                    .text_color(colors::danger())
                    .child(message.to_owned())
                    .into_any_element(),
            ),
            InspectStatus::Loading | InspectStatus::Ready => None,
        }
    }
}

impl Render for CalcsSide {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let label = self.label(cx);
        let color = match self.side {
            Side::Primary => colors::compare_added(),
            Side::Compared => theme.colors.accent,
        };
        let section = div()
            .id(self.side.prefix())
            .debug_selector(|| self.side.prefix().to_owned())
            .role(gpui::Role::Region)
            .aria_label(self.side.name())
            .flex()
            .flex_col()
            .min_w_0()
            .gap(px(8.))
            .child(build_name(label, color));
        let rows = self.header_rows(cx);
        section
            .child(
                div()
                    .flex()
                    .flex_col()
                    .text_size(px(14.))
                    .line_height(gpui::relative(theme.text.line_height))
                    .children(rows.into_iter().map(|(_, row)| row)),
            )
            .children(self.error())
    }
}
