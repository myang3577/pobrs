//! The calculation of the build for the Calcs tab with its skill group and options. The build
//! stays unchanged. A response for an older query never replaces a newer one.

use std::collections::BTreeMap;

use gpui::{Context, Entity, Task};
use pob_app::{CalcSectionView, CalcsSkillTarget, SkillChoices};
use pob_workbench::BuildView;
use pob_workbench::views::breakdown::CalcsInspectView;

use crate::workbench::WorkbenchStore;

/// What the tab calculates: a target at a build revision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct InspectQuery {
    /// Skill group and options.
    pub(super) target: CalcsSkillTarget,
    /// Build revision.
    pub(super) revision: u64,
}

struct Loaded {
    query: InspectQuery,
    view: Option<CalcsInspectView>,
    has_minion: bool,
}

/// What the tab shows of the calculation.
pub(super) struct Inspected<'a> {
    /// Sections with at least one row.
    pub(super) sections: &'a [CalcSectionView],
    /// Whether the skill has a minion to show.
    pub(super) has_minion: bool,
    /// Choices of the skill of the group.
    pub(super) choices: Option<&'a SkillChoices>,
    /// Text outputs (the effect lists).
    pub(super) strings: Option<&'a BTreeMap<String, String>>,
}

/// The sections fetch of the tab.
#[derive(Default)]
pub(super) struct Inspection {
    loaded: Option<Loaded>,
    requested: Option<InspectQuery>,
    task: Option<Task<()>>,
}

impl Inspection {
    /// Fetches `query` unless it is the last requested one.
    pub(super) fn request<V: 'static>(
        &mut self,
        store: &Entity<WorkbenchStore>,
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
        let target = query.target.clone();
        let fetch = store
            .read(cx)
            .query(move |workbench| workbench.inspect_calcs(&target, None), cx);
        self.task = Some(cx.spawn(async move |view, cx| {
            let result = fetch.await.ok();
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
                    has_minion,
                });
                on_loaded(view, cx);
            });
        }));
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
    pub(super) fn inspected<'a>(
        &'a self,
        query: Option<&InspectQuery>,
        build: &'a BuildView,
    ) -> Inspected<'a> {
        let none = Inspected {
            sections: &[],
            has_minion: false,
            choices: None,
            strings: None,
        };
        let Some(query) = query else {
            return none;
        };
        let shown = |view: &'a CalcsInspectView, has_minion: bool| Inspected {
            sections: &view.sections,
            has_minion,
            choices: view.skill_choices.as_ref(),
            strings: Some(&view.strings),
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
