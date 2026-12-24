//! Header Loadouts drop-down: switches loadouts and opens `Manage Loadouts`.

use gpui::{App, AppContext, Context, Entity};
use pob_build::LoadoutSelection;
use pob_session::BuildView;
use pob_session::views::set_views::NamedLoadoutView;
use rubigo::{Select, SelectEntry, SelectPlacement};

use super::{HeaderEvent, HeaderView};

/// Returns whether all four sets of `loadout` match the active sets of `build`.
#[must_use]
pub fn is_active_loadout(build: &BuildView, loadout: &NamedLoadoutView) -> bool {
    loadout.tree_spec == build.sets.active_spec
        && loadout.item_set == build.sets.active_item_set
        && loadout.skill_set == build.sets.active_skill_set
        && loadout.config_set == build.sets.active_config_set
}

/// The four sets of `loadout`, to switch to them.
#[must_use]
pub const fn loadout_selection(loadout: &NamedLoadoutView) -> LoadoutSelection {
    LoadoutSelection {
        tree_spec: Some(loadout.tree_spec),
        item_set: Some(loadout.item_set),
        skill_set: Some(loadout.skill_set),
        config_set: Some(loadout.config_set),
    }
}

/// The header Loadouts drop-down and the loadouts of its entries.
pub struct LoadoutsDropdown {
    select: Entity<Select>,
    loadouts: Vec<NamedLoadoutView>,
    active_index: usize,
}

impl LoadoutsDropdown {
    /// Creates the always-enabled Loadouts dropdown.
    pub(super) fn new(cx: &mut App) -> Self {
        let select = cx.new(|cx| {
            Select::new("header-loadouts", build_entries(&[]), cx)
                .aria_label("Loadouts")
                .placement(SelectPlacement::Below)
                .selected(Some(0))
        });
        Self {
            select,
            loadouts: Vec::new(),
            active_index: 0,
        }
    }

    /// Synchronizes dropdown options and active selection with `build`.
    pub fn sync(&mut self, build: &BuildView, cx: &mut App) {
        let loadouts = &build.sets.loadouts;
        let active_ix = loadouts
            .iter()
            .position(|l| is_active_loadout(build, l))
            .map_or(0, |ix| ix + 1);
        self.active_index = active_ix;
        let names = self.loadouts.iter().map(|l| &l.name);
        if names.ne(loadouts.iter().map(|l| &l.name)) {
            let entries = build_entries(loadouts);
            self.select.update(cx, |s, cx| s.set_entries(entries, cx));
        }
        self.loadouts.clone_from(loadouts);
        self.select
            .update(cx, |s, cx| s.set_selected(Some(active_ix), cx));
    }

    /// Underlying [`Select`] entity.
    #[must_use]
    pub const fn select(&self) -> &Entity<Select> {
        &self.select
    }
}

impl HeaderView {
    /// Switches to the loadout of entry `index`. A command entry opens its dialog and keeps the
    /// active loadout selected.
    pub(super) fn on_loadout_selected(&mut self, index: usize, cx: &mut Context<Self>) {
        let dropdown = &self.loadouts;
        if let Some(loadout) = index
            .checked_sub(1)
            .and_then(|ix| dropdown.loadouts.get(ix))
        {
            let selection = loadout_selection(loadout);
            self.session
                .update(cx, |s, cx| s.switch_loadout(selection, cx));
            return;
        }
        let restore = dropdown.active_index;
        dropdown
            .select
            .update(cx, |s, cx| s.set_selected(Some(restore), cx));
        let count = dropdown.loadouts.len();
        if index == count + 2 {
            cx.emit(HeaderEvent::OpenManageLoadouts);
        } else if index == count + 4 {
            cx.emit(HeaderEvent::OpenLoadoutsHelp);
        }
        // Sync at `count + 3` keeps the active selection: the entries follow the build.
    }
}

fn build_entries(loadouts: &[NamedLoadoutView]) -> Vec<SelectEntry> {
    let mut entries = Vec::with_capacity(loadouts.len() + 5);
    entries.push(SelectEntry::option("No loadout"));
    for loadout in loadouts {
        entries.push(SelectEntry::option(loadout.name.clone()));
    }
    entries.push(SelectEntry::disabled_option("\u{2014}"));
    entries.push(SelectEntry::option("Manage"));
    entries.push(SelectEntry::option("Sync"));
    entries.push(SelectEntry::option("Help >>"));
    entries
}
