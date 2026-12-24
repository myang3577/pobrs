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
    view: Option<CalcsInspectView>,
    error: Option<String>,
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

/// The sections fetch of the tab.
#[derive(Default)]
pub(crate) struct Inspection {
    loaded: Option<Loaded>,
    requested: Option<InspectQuery>,
    task: Option<Task<()>>,
}

impl Inspection {
    /// Fetches `query` unless it is the last requested one.
    pub(crate) fn request<V: 'static>(
        &mut self,
        session: &Entity<SessionController>,
        query: Option<InspectQuery>,
        cx: &mut Context<V>,
        get: fn(&mut V) -> &mut Self,
        on_loaded: fn(&mut V, &mut Context<V>),
    ) {
        if self.requested == query {
            return;
        }
        self.requested.clone_from(&query);
        let Some(query) = query else {
            self.task = None;
            return;
        };
        let (source, target) = (query.source, query.target.clone());
        let fetch = session
            .read(cx)
            .query(move |session| source.inspect(session, &target, None), cx);
        self.task = Some(cx.spawn(async move |view, cx| {
            let (result, error) = match fetch.await {
                Ok(view) => (Some(view), None),
                Err(err) => (None, Some(err.to_string())),
            };
            let _ = view.update(cx, |view, cx| {
                let inspection = get(view);
                if inspection.requested.as_ref() != Some(&query) {
                    return;
                }
                let has_minion = result
                    .as_ref()
                    .map_or_else(|| inspection.known_minion(&query), |view| view.has_minion);
                inspection.loaded = Some(Loaded {
                    query,
                    view: result,
                    error,
                    has_minion,
                });
                on_loaded(view, cx);
            });
        }));
    }

    /// Whether the response of `query` came, and the message of its failure, if it failed.
    pub(crate) fn status(&self, query: Option<&InspectQuery>) -> InspectStatus<'_> {
        match &self.loaded {
            Some(loaded) if Some(&loaded.query) == query => loaded
                .error
                .as_deref()
                .map_or(InspectStatus::Ready, InspectStatus::Failed),
            _ if query.is_none() => InspectStatus::Ready,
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

    /// What the tab shows for `query`: its response, else the last response of the same target
    /// while the new revision loads. The main skill with the default options shows the choices of
    /// the build at once.
    pub(crate) fn inspected<'a>(
        &'a self,
        query: Option<&InspectQuery>,
        build: &'a BuildView,
    ) -> Inspected<'a> {
        let none = Inspected {
            sections: &[],
            has_minion: false,
            choices: None,
            strings: None,
            stat_cells: None,
        };
        let Some(query) = query else {
            return none;
        };
        let shown = |view: &'a CalcsInspectView, has_minion: bool| Inspected {
            sections: &view.sections,
            has_minion,
            choices: view.skill_choices.as_ref(),
            strings: Some(&view.strings),
            stat_cells: Some(&view.stat_cells),
        };
        match &self.loaded {
            Some(loaded) if loaded.query == *query => loaded.view.as_ref().map_or(
                Inspected {
                    has_minion: loaded.has_minion,
                    ..none
                },
                |view| shown(view, loaded.has_minion),
            ),
            Some(Loaded {
                query: loaded_query,
                view: Some(view),
                ..
            }) if loaded_query.target == query.target => shown(view, self.known_minion(query)),
            _ if query.target == CalcsSkillTarget::default() => Inspected {
                choices: build.skill_choices.as_ref(),
                strings: Some(&build.strings),
                ..none
            },
            _ => Inspected {
                has_minion: self.known_minion(query),
                ..none
            },
        }
    }
}
