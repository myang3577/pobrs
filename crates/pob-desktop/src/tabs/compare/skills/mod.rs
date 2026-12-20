//! The Skills view of the Compare tab (upstream `CompareTab:DrawSkills`): the socket groups of both
//! builds side by side, matched by their gems, with the gems that only one group has marked, and
//! the gems that a hovered gem supports or that support it highlighted.

mod render;

use std::sync::Arc;

use gpui::{App, Context, Entity, Subscription, Task};
use pob_build::GroupGemStates;
use pob_core::Game;
use pob_data_gen::assets::GameAssetManifest;

use super::ComparedBuilds;
use crate::widgets::input::focus_within::FocusTargets;

/// The gem that the pointer is on: its side, its group, its pair, and its place in the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct HoveredGem {
    primary: bool,
    group_index: usize,
    pair: usize,
    entry: usize,
}

/// The gem states of a group, at the revision of its build.
struct LoadedStates {
    primary: bool,
    group_index: usize,
    revision: u64,
    states: GroupGemStates,
}

/// The Skills view of the Compare tab.
pub(crate) struct CompareSkills {
    model: Entity<ComparedBuilds>,
    manifest: Option<Arc<GameAssetManifest>>,
    manifest_game: Option<Game>,
    hovered: Option<HoveredGem>,
    /// The gem names, whose focus counts as a hover.
    focus: FocusTargets<HoveredGem>,
    loaded: Option<LoadedStates>,
    loading: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl CompareSkills {
    /// The view of the builds of `model`.
    pub(crate) fn new(model: Entity<ComparedBuilds>, cx: &mut Context<Self>) -> Self {
        let session = model.read(cx).session().clone();
        let subscriptions = vec![
            cx.observe(&model, |_, _, cx| cx.notify()),
            cx.observe(&session, |view, _, cx| view.sync_manifest(cx)),
        ];
        let mut view = Self {
            model,
            manifest: None,
            manifest_game: None,
            hovered: None,
            focus: FocusTargets::default(),
            loaded: None,
            loading: None,
            _subscriptions: subscriptions,
        };
        view.sync_manifest(cx);
        view
    }

    /// The focus handle of the name of the gem `entry` of the pair `pair` of a side.
    #[cfg(test)]
    pub(in crate::tabs::compare) fn gem_focus(
        &self,
        primary: bool,
        pair: usize,
        entry: usize,
    ) -> Option<gpui::FocusHandle> {
        self.focus
            .handle(|gem| gem.primary == primary && gem.pair == pair && gem.entry == entry)
    }

    /// Reads the art of the game of the active build when the game changes.
    fn sync_manifest(&mut self, cx: &mut Context<Self>) {
        let session = self.model.read(cx).session().read(cx);
        let game = session.build().map(|build| build.game);
        if game != self.manifest_game {
            self.manifest = game.and_then(|game| {
                session
                    .build_session()
                    .assets()
                    .game_asset_manifest(game)
                    .ok()
                    .flatten()
            });
            self.manifest_game = game;
        }
        cx.notify();
    }

    /// The revision of the build of a side, which a change of its gems bumps.
    fn revision(&self, primary: bool, cx: &App) -> u64 {
        let model = self.model.read(cx);
        if primary {
            model.session().read(cx).build_revision()
        } else {
            model.revision()
        }
    }

    /// The hovered gem and the states of its group, when they are loaded.
    fn hovered_states(&self, cx: &App) -> Option<(HoveredGem, &GroupGemStates)> {
        let hovered = self.hovered?;
        let loaded = self.loaded.as_ref()?;
        (loaded.primary == hovered.primary
            && loaded.group_index == hovered.group_index
            && loaded.revision == self.revision(hovered.primary, cx))
        .then_some((hovered, &loaded.states))
    }

    /// Starts or ends the hover of `gem`.
    fn set_hovered(&mut self, gem: HoveredGem, hovered: bool, cx: &mut Context<Self>) {
        if hovered {
            self.hover(gem, cx);
        } else {
            self.hover_end(gem, cx);
        }
    }

    fn hover(&mut self, gem: HoveredGem, cx: &mut Context<Self>) {
        self.hovered = Some(gem);
        cx.notify();
        let revision = self.revision(gem.primary, cx);
        let current = self.loaded.as_ref().is_some_and(|loaded| {
            loaded.primary == gem.primary
                && loaded.group_index == gem.group_index
                && loaded.revision == revision
        });
        let model = self.model.read(cx);
        let Some(index) = model.active().filter(|_| !current) else {
            return;
        };
        let (primary, group_index) = (gem.primary, gem.group_index);
        let query = model.session().read(cx).query(
            move |session| {
                if primary {
                    session.skill_group_gem_states(group_index)
                } else {
                    session.compared_group_gem_states(index, group_index)
                }
            },
            cx,
        );
        self.loading = Some(cx.spawn(async move |view, cx| {
            // Without the states, no gem is highlighted.
            let Ok(states) = query.await else {
                return;
            };
            let _ = view.update(cx, |view, cx| {
                view.loaded = Some(LoadedStates {
                    primary,
                    group_index,
                    revision,
                    states,
                });
                cx.notify();
            });
        }));
    }

    fn hover_end(&mut self, gem: HoveredGem, cx: &mut Context<Self>) {
        if self.hovered == Some(gem) {
            self.hovered = None;
            cx.notify();
        }
    }
}
