//! The calculation of a build for the Calcs tab or the Compare tab with its skill group and
//! options. The build stays unchanged. A response for an older query never replaces a newer one.

use std::collections::BTreeMap;

use gpui::{Context, Entity, Task};
use pob_build::{CalcSectionView, CalcsSkillTarget, SkillChoices};
use pob_session::views::breakdown::CalcsInspectView;
use pob_session::{BuildSession, BuildView, SessionError};

use crate::session::SessionController;

/// The build that a query calculates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CalcsSource {
    /// The active build.
    Active,
    /// The compared build at this 0-based position of the Compare tab.
    Compared(usize),
}

impl CalcsSource {
    /// Calculates the build with `target`, with the breakdown of `cell`.
    pub(crate) fn inspect(
        self,
        session: &BuildSession,
        target: &CalcsSkillTarget,
        cell: Option<&str>,
    ) -> Result<CalcsInspectView, SessionError> {
        match self {
            Self::Active => session.inspect_calcs(target, cell),
            Self::Compared(index) => session.inspect_compared_calcs(index, target, cell),
        }
    }
}

/// What a view calculates: a target of a build at a revision of that build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InspectQuery {
    /// The calculated build.
    pub(crate) source: CalcsSource,
    /// Skill group and options.
    pub(crate) target: CalcsSkillTarget,
    /// Revision of the build.
    pub(crate) revision: u64,
}

struct Loaded {
    query: InspectQuery,
    /// The calculation, or the message of its failure.
    result: Result<CalcsInspectView, String>,
    has_minion: bool,
}

/// What the tab shows of the calculation.
pub(crate) struct Inspected<'a> {
    /// Sections with at least one row.
    pub(crate) sections: &'a [CalcSectionView],
    /// Whether the skill has a minion to show.
    pub(crate) has_minion: bool,
    /// Choices of the skill of the group.
    pub(crate) choices: Option<&'a SkillChoices>,
    /// Text outputs (the effect lists).
    pub(crate) strings: Option<&'a BTreeMap<String, String>>,
    /// The cell that explains each sidebar stat, by its breakdown key.
    pub(crate) stat_cells: Option<&'a BTreeMap<String, String>>,
}

/// How far the calculation of a query is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InspectStatus<'a> {
    /// The response has not come yet.
    Loading,
    /// The response came, or nothing is calculated.
    Ready,
    /// The calculation failed with this message.
    Failed(&'a str),
}

/// The calculation that a view shows.
#[derive(Default)]
pub(crate) struct Inspection {
    query: Option<InspectQuery>,
    loaded: Option<Loaded>,
    task: Option<Task<()>>,
}

impl Inspection {
    /// What the view calculates. `None` without a calculated build.
    pub(crate) const fn query(&self) -> Option<&InspectQuery> {
        self.query.as_ref()
    }

    /// Calculates nothing, as without a build.
    pub(crate) fn stop(&mut self) {
        self.query = None;
        self.task = None;
    }

    /// Fetches `query` unless it is the last requested one.
    pub(crate) fn request<V: 'static>(
        &mut self,
        session: &Entity<SessionController>,
        query: Option<InspectQuery>,
        cx: &mut Context<V>,
        get: fn(&mut V) -> &mut Self,
        on_loaded: fn(&mut V, &mut Context<V>),
    ) {
        if self.query == query {
            return;
        }
        let Some(query) = query else {
            self.stop();
            return;
        };
        self.query = Some(query.clone());
        let (source, target) = (query.source, query.target.clone());
        let fetch = session
            .read(cx)
            .query(move |session| source.inspect(session, &target, None), cx);
        self.task = Some(cx.spawn(async move |view, cx| {
            let result = fetch.await.map_err(|err| err.to_string());
            let _ = view.update(cx, |view, cx| {
                let inspection = get(view);
                if inspection.query.as_ref() != Some(&query) {
                    return;
                }
                let has_minion = match &result {
                    Ok(view) => view.has_minion,
                    Err(_) => inspection.known_minion(&query),
                };
                inspection.loaded = Some(Loaded {
                    query,
                    result,
                    has_minion,
                });
                on_loaded(view, cx);
            });
        }));
    }

    /// Whether the response of the query came, and the message of its failure, if it failed.
    pub(crate) fn status(&self) -> InspectStatus<'_> {
        match (&self.query, &self.loaded) {
            (None, _) => InspectStatus::Ready,
            (Some(query), Some(loaded)) if loaded.query == *query => match &loaded.result {
                Ok(_) => InspectStatus::Ready,
                Err(message) => InspectStatus::Failed(message),
            },
            _ => InspectStatus::Loading,
        }
    }

    /// Whether the last response is for the same skill group and has a minion, so that the minion
    /// option stays while the tab calculates new options.
    fn known_minion(&self, query: &InspectQuery) -> bool {
        self.loaded.as_ref().is_some_and(|loaded| {
            loaded.has_minion && loaded.query.target.group_index == query.target.group_index
        })
    }

    /// What the view shows for its query: the response, else the last response of the same target
    /// while the new revision loads. The main skill with the default options shows the choices of
    /// the build at once.
    pub(crate) fn inspected<'a>(&'a self, build: &'a BuildView) -> Inspected<'a> {
        let none = |has_minion| Inspected {
            sections: &[],
            has_minion,
            choices: None,
            strings: None,
            stat_cells: None,
        };
        let Some(query) = &self.query else {
            return none(false);
        };
        let has_minion = self.known_minion(query);
        let loaded = self
            .loaded
            .as_ref()
            .filter(|loaded| loaded.query.target == query.target);
        match loaded {
            Some(Loaded {
                result: Ok(view), ..
            }) => Inspected {
                sections: &view.sections,
                has_minion,
                choices: view.skill_choices.as_ref(),
                strings: Some(&view.strings),
                stat_cells: Some(&view.stat_cells),
            },
            Some(loaded) if loaded.query == *query => none(has_minion),
            _ if query.target == CalcsSkillTarget::default() => Inspected {
                choices: build.skill_choices.as_ref(),
                strings: Some(&build.strings),
                ..none(false)
            },
            _ => none(has_minion),
        }
    }
}
