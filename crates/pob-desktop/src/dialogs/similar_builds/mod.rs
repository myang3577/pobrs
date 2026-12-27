//! `Similar builds on poe.ninja`: a poe.ninja builds search for builds like the active build, as a
//! link that the user copies or opens. The app only gets the public league list from poe.ninja.

pub(crate) mod leagues;

use gpui::{
    AnyElement, AppContext, ClipboardItem, Context, Div, Entity, EventEmitter, IntoElement,
    ParentElement, Render, ScrollHandle, SharedString, Styled, Subscription, Task, Window, div,
    prelude::*, px,
};
use pob_core::Game;
use pob_session::BuildView;
use pob_session::poe_ninja::{BuildLeague, FilterGroup, SimilarBuildFilters, SkillFilter};
use rubigo::{
    Button, Checkbox, Modal, Scrollbar, Select, SelectEntry, SelectEvent, TextInput, Theme,
};

use crate::dialogs::form_helpers::labeled_field;
use crate::dialogs::sets::render_error_box;
use crate::session::SessionController;

use self::leagues::{LeagueList, PoeNinjaLeagues};

/// Events emitted by [`SimilarBuildsModal`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SimilarBuildsEvent {
    /// The user closed the dialog.
    Close,
}

/// The widest the league drop-down grows.
const LEAGUE_SELECT_MAX_WIDTH: f32 = 320.;

/// The width of a column of filters. Three columns fit in the dialog.
const COLUMN_WIDTH: f32 = 196.;

/// The width of a column of skill gems. Two columns fit in the dialog, because gem names are long.
const SKILL_COLUMN_WIDTH: f32 = 308.;

/// The space before the support gems of a skill gem.
const SUPPORT_INDENT: f32 = 20.;

/// The dialog that makes a poe.ninja link to builds like the active build.
pub struct SimilarBuildsModal {
    game: Game,
    /// The filters that match the build. `None` until they load.
    candidates: Option<SimilarBuildFilters>,
    /// The checked filters.
    selection: SimilarBuildFilters,
    /// The link of the search. `None` while the leagues or the filters load.
    url: Option<String>,
    /// The leagues of the drop-down. Empty while they load.
    leagues: Vec<BuildLeague>,
    /// The chosen league of [`Self::leagues`].
    league: Option<usize>,
    /// Why the league list of poe.ninja did not load. The drop-down has only Standard
    /// then.
    league_error: Option<String>,
    league_select: Entity<Select>,
    link_input: Entity<TextInput>,
    filter_scroll: ScrollHandle,
    /// Why the filters did not load.
    error: Option<String>,
    _load_task: Task<()>,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<SimilarBuildsEvent> for SimilarBuildsModal {}

impl SimilarBuildsModal {
    /// Opens the dialog for `build` with the current league of its game.
    pub fn new(
        session: &Entity<SessionController>,
        build: BuildView,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let game = build.game;
        let league_select = cx.new(|cx| {
            Select::new("similar-builds-league-select", Vec::new(), cx)
                .aria_label("League")
                .placeholder("Loading leagues…")
                .disabled(true)
                .fit_widest_option(px(LEAGUE_SELECT_MAX_WIDTH))
        });
        let link_input = cx.new(|cx| {
            TextInput::new(window, cx)
                .read_only()
                .placeholder("Link will appear once leagues load")
                .aria_label("poe.ninja link")
        });
        let subscriptions = [
            cx.subscribe(&league_select, |this, _, event: &SelectEvent, cx| {
                if let SelectEvent::Change(index) = event {
                    this.choose_league(*index, cx);
                }
            }),
            cx.observe_global::<PoeNinjaLeagues>(move |this, cx| {
                if let Some(list) = PoeNinjaLeagues::list(game, cx) {
                    this.show_leagues(list, cx);
                }
            }),
        ];
        let query = session
            .read(cx)
            .query(move |session| session.similar_build_filters(&build), cx);
        let load_task = cx.spawn(async move |this, cx| {
            let result = query.await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(candidates) => {
                        this.selection = candidates.default_selection();
                        this.candidates = Some(candidates);
                        this.refresh_link(cx);
                    }
                    Err(error) => this.error = Some(error.to_string()),
                }
                cx.notify();
            });
        });
        let mut modal = Self {
            game,
            candidates: None,
            selection: SimilarBuildFilters::default(),
            url: None,
            leagues: Vec::new(),
            league: None,
            league_error: None,
            league_select,
            link_input,
            filter_scroll: ScrollHandle::new(),
            error: None,
            _load_task: load_task,
            _subscriptions: subscriptions,
        };
        let list = PoeNinjaLeagues::open(game, cx);
        modal.show_leagues(list, cx);
        modal
    }

    /// The link of the search. `None` while the leagues or the filters load.
    #[must_use]
    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }

    /// The URL league of the chosen league. `None` while the leagues load.
    #[must_use]
    pub fn league(&self) -> Option<&str> {
        self.chosen_league().map(|league| league.slug.as_str())
    }

    /// The leagues of the drop-down. Empty while they load.
    #[must_use]
    pub fn leagues(&self) -> &[BuildLeague] {
        &self.leagues
    }

    /// The league drop-down.
    #[must_use]
    pub const fn league_select(&self) -> &Entity<Select> {
        &self.league_select
    }

    /// Why the league list of poe.ninja did not load, if it did not.
    #[must_use]
    pub fn league_error(&self) -> Option<&str> {
        self.league_error.as_deref()
    }

    /// Why the filters of the build did not load, if they did not.
    #[must_use]
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Copies the link to the clipboard.
    pub fn copy_link(&mut self, cx: &mut Context<Self>) {
        if let Some(url) = self.url.clone() {
            cx.write_to_clipboard(ClipboardItem::new_string(url));
        }
    }

    /// Opens the link in the browser of the system.
    pub fn open_link(&mut self, cx: &mut Context<Self>) {
        if let Some(url) = &self.url {
            cx.open_url(url);
        }
    }

    fn chosen_league(&self) -> Option<&BuildLeague> {
        self.league.and_then(|index| self.leagues.get(index))
    }

    /// Shows the leagues of `list` and chooses the current league. A failed list shows only
    /// Standard. A list that did not change keeps the choice.
    fn show_leagues(&mut self, list: LeagueList, cx: &mut Context<Self>) {
        let (leagues, error) = match list {
            LeagueList::Loading => (Vec::new(), None),
            LeagueList::Ready(leagues) => (leagues, None),
            LeagueList::Failed(error) => (BuildLeague::fallback(), Some(error)),
        };
        if leagues == self.leagues && error == self.league_error {
            return;
        }
        self.league_error = error;
        if leagues != self.leagues {
            self.leagues = leagues;
            self.league = (!self.leagues.is_empty()).then_some(0);
            let entries = self
                .leagues
                .iter()
                .map(|league| SelectEntry::option(league.display_name.clone()))
                .collect();
            let (league, loading) = (self.league, self.leagues.is_empty());
            self.league_select.update(cx, |select, cx| {
                select.set_entries(entries, cx);
                select.set_selected(league, cx);
                select.set_disabled(loading, cx);
            });
        }
        self.refresh_link(cx);
        cx.notify();
    }

    fn choose_league(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.leagues.len() {
            self.league = Some(index);
            self.refresh_link(cx);
            cx.notify();
        }
    }

    fn refresh_link(&mut self, cx: &mut Context<Self>) {
        self.url = self
            .candidates
            .as_ref()
            .zip(self.chosen_league())
            .and_then(|(_, league)| self.selection.search(self.game, &league.slug).url().ok());
        let text = self.url.clone().unwrap_or_default();
        self.link_input
            .update(cx, |input, cx| input.set_text(text, cx));
    }

    /// Changes the checked filters with `change`, which also gets the filters of the build.
    fn change_selection(
        &mut self,
        change: impl FnOnce(&mut SimilarBuildFilters, &SimilarBuildFilters),
        cx: &mut Context<Self>,
    ) {
        let Some(candidates) = &self.candidates else {
            return;
        };
        change(&mut self.selection, candidates);
        self.refresh_link(cx);
        cx.notify();
    }

    /// The checkbox `name` with the ID `id`. A click runs `set` with the new state. The ID has the
    /// kind of the filter, because an item, a keystone, and a skill can have the same name.
    fn render_check(
        (id, name): (String, &str),
        checked: bool,
        set: impl Fn(&mut SimilarBuildFilters, &SimilarBuildFilters, bool) + 'static,
        cx: &Context<Self>,
    ) -> Div {
        let selector = format!("similar-builds-check-{id}");
        let entity = cx.entity().downgrade();
        div().debug_selector(move || selector).child(
            Checkbox::new(
                SharedString::from(format!("similar-builds-{id}")),
                name.to_owned(),
                checked,
            )
            .on_change(move |&checked, _, cx| {
                let _ = entity.update(cx, |this, cx| {
                    this.change_selection(
                        |selection, candidates| set(selection, candidates, checked),
                        cx,
                    );
                });
            }),
        )
    }

    fn render_group(
        &self,
        candidates: &SimilarBuildFilters,
        group: FilterGroup,
        cx: &Context<Self>,
    ) -> Div {
        let selected = self.selection.names(group);
        let checks = candidates.names(group).iter().map(|name| {
            let target = name.clone();
            Self::render_check(
                (format!("{group:?}-{name}"), name),
                selected.contains(name),
                move |selection, candidates, checked| {
                    selection.set_checked(candidates, (group, &target), checked);
                },
                cx,
            )
        });
        column(cx)
            .child(group_title(group.title(), cx))
            .children(checks)
    }

    /// The checkbox of a skill gem, with its support gems below it.
    fn render_skill(&self, skill: &SkillFilter, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let target = skill.name.clone();
        let checked = self.selection.skill(&skill.name).is_some();
        let supports = skill.supports.iter().map(|support| {
            let target = (skill.name.clone(), support.clone());
            Self::render_check(
                (
                    format!("support-{}/{support}", skill.name),
                    support.strip_suffix(" Support").unwrap_or(support),
                ),
                self.selection.has_support(&skill.name, support),
                move |selection, candidates, checked| {
                    let (skill, support) = &target;
                    selection.set_support_checked(candidates, (skill, support), checked);
                },
                cx,
            )
        });
        column(cx)
            .w(px(SKILL_COLUMN_WIDTH))
            .child(Self::render_check(
                (format!("skill-{}", skill.name), &skill.name),
                checked,
                move |selection, candidates, checked| {
                    selection.set_skill_checked(candidates, &target, checked);
                },
                cx,
            ))
            .when(!skill.supports.is_empty(), |block| {
                block.child(
                    div()
                        .flex()
                        .flex_col()
                        .items_start()
                        .gap(theme.space.xs)
                        .pl(px(SUPPORT_INDENT))
                        .children(supports),
                )
            })
    }

    /// The main skill and the skill gems with support gems, each in a block, then the other skill
    /// gems in one column.
    fn render_skills(&self, candidates: &SimilarBuildFilters, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let (linked, single): (Vec<_>, Vec<_>) = candidates
            .skills
            .iter()
            .partition(|skill| skill.is_main || !skill.supports.is_empty());
        let single = single.into_iter().map(|skill| self.render_skill(skill, cx));
        let single =
            (single.len() > 0).then(|| column(cx).w(px(SKILL_COLUMN_WIDTH)).children(single));
        div()
            .flex()
            .flex_col()
            .gap(theme.space.xs)
            .w_full()
            .child(group_title("Skills and their supports", cx))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap(theme.space.md)
                    .children(linked.into_iter().map(|skill| self.render_skill(skill, cx)))
                    .children(single),
            )
    }

    /// The checkbox groups of the build. Groups without a filter do not show. Only this area
    /// scrolls, so the league, the link, and the buttons stay visible.
    fn render_filters(&self, candidates: &SimilarBuildFilters, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let groups: Vec<AnyElement> = FilterGroup::ALL
            .into_iter()
            .filter(|&group| !candidates.names(group).is_empty())
            .map(|group| self.render_group(candidates, group, cx).into_any_element())
            .collect();
        div()
            .relative()
            .flex()
            .min_h_0()
            .child(
                div()
                    .id("similar-builds-filters")
                    .debug_selector(|| "similar-builds-filters".to_owned())
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap(theme.space.md)
                    .w_full()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.filter_scroll)
                    .children(groups)
                    .when(!candidates.skills.is_empty(), |filters| {
                        filters.child(self.render_skills(candidates, cx))
                    }),
            )
            .child(
                Scrollbar::vertical("similar-builds-filters-scrollbar", &self.filter_scroll)
                    .overlay(),
            )
    }
}

/// A column of checkboxes.
fn column(cx: &Context<SimilarBuildsModal>) -> Div {
    div()
        .flex()
        .flex_col()
        .items_start()
        .gap(Theme::get(cx).space.xs)
        .w(px(COLUMN_WIDTH))
}

fn group_title(title: &'static str, cx: &Context<SimilarBuildsModal>) -> Div {
    let theme = Theme::get(cx);
    div()
        .text_size(theme.text.compact)
        .font_weight(theme.text.section_weight)
        .text_color(theme.colors.text_muted)
        .child(title)
}

impl Render for SimilarBuildsModal {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let note = |text: SharedString| {
            div()
                .flex_none()
                .text_size(theme.text.small)
                .text_color(theme.colors.text_muted)
                .child(text)
        };
        let disabled = self.url.is_none();
        let close = cx.entity().downgrade();
        let copy = cx.entity().downgrade();
        let open = cx.entity().downgrade();

        Modal::new("similar-builds-modal", "Similar builds on poe.ninja")
            .w(px(680.))
            .on_close(move |_, cx| {
                let _ = close.update(cx, |_, cx| cx.emit(SimilarBuildsEvent::Close));
            })
            .child(
                labeled_field(
                    "League",
                    div()
                        .debug_selector(|| "similar-builds-league".to_owned())
                        .child(self.league_select.clone()),
                    cx,
                )
                .flex_none(),
            )
            .when_some(self.league_error.as_deref(), |modal, error| {
                modal.child(
                    render_error_box(&format!("{error}. Only Standard is available."), cx)
                        .flex_none(),
                )
            })
            .when_some(self.candidates.as_ref(), |modal, candidates| {
                modal.child(self.render_filters(candidates, cx))
            })
            .child(
                div()
                    .flex_none()
                    .debug_selector(|| "similar-builds-link".to_owned())
                    .child(self.link_input.clone()),
            )
            .child(note(
                "The link only includes the filters you check above.".into(),
            ))
            .when_some(self.error.as_deref(), |modal, error| {
                modal.child(render_error_box(error, cx).flex_none())
            })
            .footer(
                Button::new("similar-builds-copy", "Copy link")
                    .disabled(disabled)
                    .on_click(move |_, _, cx| {
                        let _ = copy.update(cx, Self::copy_link);
                    }),
            )
            .footer(
                Button::new("similar-builds-open", "Open in browser")
                    .primary()
                    .disabled(disabled)
                    .on_click(move |_, _, cx| {
                        let _ = open.update(cx, Self::open_link);
                    }),
            )
    }
}
