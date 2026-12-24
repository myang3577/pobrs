//! The effects of the check boxes on the build, calculated in the background for one revision of
//! the build at a time.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use gpui::{Context, Entity};
use pob_build::CancelToken;
use pob_session::views::config_tab::effect::{EffectTarget, OptionEffect};

use crate::session::{CancelableTask, SessionController};

/// The number of effects that one step of the calculation adds to the page.
const STEP: usize = 8;

/// A calculation of the effects of some check boxes.
struct Pass {
    targets: HashSet<EffectTarget>,
    _task: CancelableTask,
}

/// What the tile of a check box says about its effect.
pub(super) enum Effect<'a> {
    /// The first calculation did not finish.
    Pending,
    /// Neither the damage nor the hit pool changes.
    NoChange,
    Change(&'a OptionEffect),
}

/// The effects of the check boxes. After an edit, the effects of the build before it stay until
/// the new ones replace them.
pub(super) struct Effects {
    session: Entity<SessionController>,
    /// The generation and the revision of the build that `known` is of.
    build: (u64, u64),
    /// The check boxes with a result for `build`.
    known: HashSet<EffectTarget>,
    /// The effect of each option ID. `None` when neither the damage nor the hit pool changes.
    shown: HashMap<String, Option<OptionEffect>>,
    pass: Option<Pass>,
}

impl Effects {
    pub(super) fn new(session: Entity<SessionController>) -> Self {
        Self {
            session,
            build: (0, 0),
            known: HashSet::new(),
            shown: HashMap::new(),
            pass: None,
        }
    }

    /// The effect of the option with `id`.
    pub(super) fn get(&self, id: &str) -> Effect<'_> {
        match self.shown.get(id) {
            None => Effect::Pending,
            Some(None) => Effect::NoChange,
            Some(Some(effect)) => Effect::Change(effect),
        }
    }

    /// Calculates the effects of `targets` that the current build has no result for, in their
    /// order. An edit of the build cancels the calculation.
    pub(super) fn update(&mut self, targets: Vec<EffectTarget>, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        let build = (session.build_generation(), session.build_revision());
        if self.build != build {
            if self.build.0 != build.0 {
                self.shown.clear();
            }
            self.build = build;
            self.known.clear();
            self.pass = None;
        }
        let missing: Vec<EffectTarget> = targets
            .into_iter()
            .filter(|target| !self.known.contains(target))
            .collect();
        let running = |target| {
            self.pass
                .as_ref()
                .is_some_and(|pass| pass.targets.contains(target))
        };
        if missing.iter().all(running) {
            return;
        }
        self.pass = Some(self.start(missing, cx));
    }

    /// Stops the calculation. The next update continues with the check boxes without a result.
    pub(super) fn stop(&mut self) {
        self.pass = None;
    }

    fn start(&self, targets: Vec<EffectTarget>, cx: &Context<Self>) -> Pass {
        let cancel = CancelToken::new();
        let (token, session) = (cancel.clone(), self.session.clone());
        let queued = targets.iter().cloned().collect();
        let task = cx.spawn(async move |effects, cx| {
            let copy = session.read_with(cx, |session, cx| {
                session.query(pob_session::BuildSession::effect_build, cx)
            });
            let Ok(build) = copy.await else {
                return;
            };
            let build = Arc::new(build);
            for step in targets.chunks(STEP) {
                let (build, token, step) = (Arc::clone(&build), token.clone(), step.to_vec());
                let results = session.read_with(cx, |session, cx| {
                    session.query(move |_| Ok(build.effects(&step, &token)), cx)
                });
                let Ok(results) = results.await else {
                    return;
                };
                let stored = effects.update(cx, |effects, cx| {
                    for (target, effect) in results {
                        effects.shown.insert(target.id.clone(), effect);
                        effects.known.insert(target);
                    }
                    cx.notify();
                });
                if stored.is_err() {
                    return;
                }
            }
        });
        Pass {
            targets: queued,
            _task: CancelableTask::new(cancel, task),
        }
    }
}
