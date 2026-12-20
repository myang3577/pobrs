//! Header Loadouts drop-down: switches loadouts and opens `Manage Loadouts`.

use gpui::{
    App, AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement, Styled,
    Subscription, div, px,
};
use pob_build::LoadoutSelection;
use pob_session::BuildView;
use pob_session::views::set_views::NamedLoadoutView;
use rubigo::{Select, SelectEntry, SelectEvent, SelectPlacement};

use crate::session::SessionController;

/// Action emitted when the user selects a modal trigger from [`LoadoutsDropdown`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadoutsAction {
    /// Open `Manage Loadouts`.
    Manage,
    /// Open `Loadouts` help modal.
    Help,
}

/// Returns whether all four sets of `loadout` match the active sets of `build`.
#[must_use]
pub fn is_active_loadout(build: &BuildView, loadout: &NamedLoadoutView) -> bool {
    loadout.tree_spec == build.sets.active_spec
        && loadout.item_set == build.sets.active_item_set
        && loadout.skill_set == build.sets.active_skill_set
        && loadout.config_set == build.sets.active_config_set
}

/// Stateful controller for the header Loadouts dropdown.
pub struct LoadoutsDropdown {
    select: Entity<Select>,
    loadouts: Vec<NamedLoadoutView>,
    active_index: usize,
    last_names: Vec<String>,
    _subscription: Subscription,
}

impl LoadoutsDropdown {
    /// Creates the always-enabled Loadouts dropdown bound to `session`.
    pub fn new<V: 'static>(
        session: Entity<SessionController>,
        access: fn(&mut V) -> &mut Self,
        on_action: fn(&mut V, LoadoutsAction, &mut Context<V>),
        cx: &mut Context<V>,
    ) -> Self {
        let select = cx.new(|cx| {
            Select::new("header-loadouts", build_entries(&[]), cx)
                .aria_label("Loadouts")
                .placement(SelectPlacement::Below)
                .compact()
                .selected(Some(0))
        });

        let subscription = cx.subscribe(&select, move |view, _, event: &SelectEvent, cx| {
            let SelectEvent::Change(index) = *event else {
                return;
            };
            let this = access(view);
            let count = this.loadouts.len();
            let manage_ix = count + 2;
            let sync_ix = count + 3;
            let help_ix = count + 4;

            if index >= 1 && index <= count {
                let loadout = &this.loadouts[index - 1];
                let selection = LoadoutSelection {
                    tree_spec: Some(loadout.tree_spec),
                    item_set: Some(loadout.item_set),
                    skill_set: Some(loadout.skill_set),
                    config_set: Some(loadout.config_set),
                };
                session.update(cx, |s, cx| s.switch_loadout(selection, cx));
            } else {
                let restore = this.active_index;
                this.select
                    .update(cx, |s, cx| s.set_selected(Some(restore), cx));
                if index == manage_ix {
                    on_action(view, LoadoutsAction::Manage, cx);
                } else if index == help_ix {
                    on_action(view, LoadoutsAction::Help, cx);
                } else if index == sync_ix {
                    // Loadouts list updates from BuildView; Sync keeps the active selection.
                }
            }
        });

        Self {
            select,
            loadouts: Vec::new(),
            active_index: 0,
            last_names: Vec::new(),
            _subscription: subscription,
        }
    }

    /// Synchronizes dropdown options and active selection with `build`.
    pub fn sync(&mut self, build: &BuildView, cx: &mut App) {
        let names: Vec<String> = build.sets.loadouts.iter().map(|l| l.name.clone()).collect();
        let active_ix = build
            .sets
            .loadouts
            .iter()
            .position(|l| is_active_loadout(build, l))
            .map_or(0, |ix| ix + 1);
        self.loadouts.clone_from(&build.sets.loadouts);
        self.active_index = active_ix;
        if self.last_names != names {
            let entries = build_entries(&names);
            self.select.update(cx, |s, cx| s.set_entries(entries, cx));
            self.last_names = names;
        }
        self.select
            .update(cx, |s, cx| s.set_selected(Some(active_ix), cx));
    }

    /// Underlying [`Select`] entity.
    #[must_use]
    pub const fn select(&self) -> &Entity<Select> {
        &self.select
    }

    /// Renders the header Loadouts select container.
    #[must_use]
    pub fn render(&self) -> impl IntoElement {
        div()
            .debug_selector(|| "header-loadouts".to_owned())
            .w(px(190.))
            .child(self.select.clone())
    }
}

fn build_entries(names: &[String]) -> Vec<SelectEntry> {
    let mut entries = Vec::with_capacity(names.len() + 5);
    entries.push(SelectEntry::option("Loadouts:"));
    for name in names {
        entries.push(SelectEntry::option(name.clone()));
    }
    entries.push(SelectEntry::disabled_option("-----"));
    entries.push(SelectEntry::option("Manage"));
    entries.push(SelectEntry::option("Sync"));
    entries.push(SelectEntry::option("Help >>"));
    entries
}
