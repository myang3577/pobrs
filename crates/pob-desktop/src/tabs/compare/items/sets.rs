//! The item set and tree set selects of each build, as upstream's set rows of the Items view.

use gpui::{App, Context, Div, Entity, Subscription, prelude::*};
use pob_session::BuildView;
use pob_session::edit::sets::compare::ComparedEdit;
use rubigo::{Select, SelectEvent};

use super::CompareItems;
use crate::tabs::compare::bars::probe;
use crate::tabs::compare::bars::sets::{SetKind, sync_set_list};

/// A set select of one build.
struct SetSelect {
    kind: SetKind,
    primary: bool,
    select: Entity<Select>,
    ids: Vec<u32>,
    selector: &'static str,
}

/// The four set selects of the view: the item sets, then the tree sets, of the active build and
/// of the compared build.
pub(super) struct SideSets {
    selects: [SetSelect; 4],
}

const SELECTS: [(SetKind, bool, &str, &str); 4] = [
    (
        SetKind::Item,
        true,
        "compare-items-item-set-primary",
        "Primary gear set",
    ),
    (
        SetKind::Item,
        false,
        "compare-items-item-set-compared",
        "Compared build gear set",
    ),
    (
        SetKind::Tree,
        true,
        "compare-items-tree-set-primary",
        "Primary tree set",
    ),
    (
        SetKind::Tree,
        false,
        "compare-items-tree-set-compared",
        "Compared build tree set",
    ),
];

impl SideSets {
    pub(super) fn new(cx: &mut Context<CompareItems>) -> (Self, Vec<Subscription>) {
        let selects = SELECTS.map(|(kind, primary, selector, aria)| SetSelect {
            kind,
            primary,
            select: cx.new(|cx| {
                Select::new(selector, Vec::new(), cx)
                    .aria_label(aria)
                    .compact()
            }),
            ids: Vec::new(),
            selector,
        });
        let subscriptions = selects
            .iter()
            .enumerate()
            .map(|(at, set)| {
                cx.subscribe(&set.select, move |view, _, event, cx| {
                    if let SelectEvent::Change(index) = *event {
                        view.select_set(at, index, cx);
                    }
                })
            })
            .collect();
        (Self { selects }, subscriptions)
    }

    pub(super) fn sync(&mut self, primary: &BuildView, compared: &BuildView, cx: &mut App) {
        for set in &mut self.selects {
            let build = if set.primary { primary } else { compared };
            set.ids = sync_set_list(&set.select, set.kind, build, cx);
        }
    }

    /// The selects of `kind`: of the active build, then of the compared build.
    pub(super) fn cells(&self, kind: SetKind) -> impl Iterator<Item = Div> {
        self.selects
            .iter()
            .filter(move |set| set.kind == kind)
            .map(|set| probe(set.selector, set.select.clone()))
    }
}

impl CompareItems {
    /// Selects the set at `index` of the select at `at`: an edit of the active build or of the
    /// compared build.
    fn select_set(&mut self, at: usize, index: usize, cx: &mut Context<Self>) {
        let Some(set) = self.sets.selects.get(at) else {
            return;
        };
        let Some(&id) = set.ids.get(index) else {
            return;
        };
        let kind = set.kind;
        if set.primary {
            self.session(cx).update(cx, |session, cx| match kind {
                SetKind::Tree => session.run_edit(move |session| session.set_active_spec(id), cx),
                SetKind::Skill | SetKind::Item | SetKind::Config => {
                    session.run_edit(move |session| session.set_active_item_set(id), cx);
                }
            });
        } else {
            let selection = kind.selection(id);
            self.model.update(cx, |model, cx| {
                model.edit(ComparedEdit::Sets { selection }, cx);
            });
        }
    }
}
