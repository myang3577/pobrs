//! User actions and `<TimelessData>` persistence handlers for [`TimelessFinderEntity`].

use gpui::{App, Context};
use pob_workbench::settings::view_state::ViewStateChange;

use super::saved::{conqueror_saved_id, ensure_saved_defaults};
use super::search_list::{
    REQUIRED_SLIDER, has_second_stat, row_of, row_weights, with_added_row, with_ascendancy_outcome,
    with_node_weights,
};
use super::state::{SearchListTab, TimelessFinderEntity};

impl TimelessFinderEntity {
    pub(crate) fn persist_saved(&mut self, cx: &mut Context<Self>) {
        self.saved = ensure_saved_defaults(self.saved.clone(), self.jewel_type);
        let view = self.saved.clone();
        self.store.update(cx, |store, cx| {
            store.set_view_state(ViewStateChange::TimelessFinder(view), cx);
        });
    }

    pub(crate) fn clear_results(&mut self) {
        self.op_req_id = self.op_req_id.wrapping_add(1);
        self.op_pending = None;
        self.op_error = None;
        self.searched = None;
        self.result = None;
        self.added_seeds.clear();
        self.op_task = None;
    }

    pub(crate) fn select_jewel_type(&mut self, id: u8, cx: &mut Context<Self>) {
        if self.jewel_type == id {
            return;
        }
        self.jewel_type = id;
        self.conqueror_pick = None;
        self.protected_nodes.clear();
        self.selected_mod_id = None;
        self.clear_results();
        if self.saved.jewel_type != Some(u32::from(id)) {
            self.saved.jewel_type = Some(u32::from(id));
            self.saved.conqueror = Some(1);
            self.clear_saved_lists(cx);
        }
        self.persist_saved(cx);
        self.load_catalog(cx);
        cx.notify();
    }

    pub(super) fn select_conqueror(&mut self, name: &str, cx: &mut Context<Self>) {
        self.conqueror_pick = Some(name.to_owned());
        self.clear_results();
        if let Some(jewel) = self.current_jewel() {
            self.saved.conqueror = Some(conqueror_saved_id(jewel, name));
            self.persist_saved(cx);
        }
        cx.notify();
    }

    pub(super) fn select_socket(&mut self, node_id: u32, cx: &mut Context<Self>) {
        self.socket_pick = Some(node_id);
        self.protected_nodes.clear();
        self.clear_results();
        self.saved.socket = Some(i64::from(node_id));
        self.persist_saved(cx);
        cx.notify();
    }

    pub(crate) fn toggle_allocated_only(&mut self, checked: bool, cx: &mut Context<Self>) {
        self.allocated_only = checked;
        self.clear_results();
        self.saved.socket_filter = checked;
        self.persist_saved(cx);
        cx.notify();
    }

    pub(crate) fn set_node_distance(&mut self, dist: u32, cx: &mut Context<Self>) {
        self.node_distance = dist.min(10);
        self.clear_results();
        self.saved.socket_filter_distance = self.node_distance;
        self.persist_saved(cx);
        cx.notify();
    }

    pub(crate) fn toggle_socket_jewel(&mut self, checked: bool, cx: &mut Context<Self>) {
        self.saved.socket_allocate = checked;
        self.persist_saved(cx);
        cx.notify();
    }

    pub(crate) fn toggle_protected_node(
        &mut self,
        node_id: u32,
        checked: bool,
        cx: &mut Context<Self>,
    ) {
        if checked {
            if !self.protected_nodes.contains(&node_id) {
                self.protected_nodes.push(node_id);
            }
        } else {
            self.protected_nodes.retain(|&id| id != node_id);
        }
        self.clear_results();
        cx.notify();
    }

    pub(super) fn select_ascendancy_outcome(
        &mut self,
        outcome: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        let next = with_ascendancy_outcome(self.desired_text(), outcome);
        self.saved.search_list = Some(next.clone());
        if self.active_tab == SearchListTab::Desired {
            self.list_input
                .update(cx, |input, cx| input.set_text(next, cx));
        }
        self.persist_saved(cx);
        cx.notify();
    }

    pub(crate) fn select_tab(&mut self, tab: SearchListTab, cx: &mut Context<Self>) {
        if self.active_tab == tab {
            return;
        }
        self.active_tab = tab;
        let text = self.active_list_text().to_owned();
        self.list_input.update(cx, |input, cx| {
            input.set_text(text, cx);
            input.set_aria_label(tab.label(), cx);
        });
        cx.notify();
    }

    pub(super) fn set_active_list_text(&mut self, text: String, cx: &mut Context<Self>) {
        match self.active_tab {
            SearchListTab::Desired => self.saved.search_list = Some(text),
            SearchListTab::Fallback => self.saved.search_list_fallback = Some(text),
        }
        self.persist_saved(cx);
        cx.notify();
    }

    pub(crate) fn select_node_mod(&mut self, mod_id: Option<String>, cx: &mut Context<Self>) {
        let Some(id) = mod_id else {
            self.selected_mod_id = None;
            self.secondary_slider
                .update(cx, |s, cx| s.set_disabled(false, cx));
            cx.notify();
            return;
        };
        let Some(mod_opt) = self
            .catalog
            .as_ref()
            .and_then(|c| c.searchable_mods.iter().find(|m| m.id == id))
            .cloned()
        else {
            return;
        };
        let second_enabled = has_second_stat(&mod_opt);
        self.selected_mod_id = Some(id.clone());
        self.secondary_slider
            .update(cx, |s, cx| s.set_disabled(!second_enabled, cx));
        let forced_sec = (!second_enabled).then_some(0.0);
        let text = self.active_list_text().to_owned();
        if let Some(existing) = row_of(&text, &id) {
            self.weights = row_weights(&existing, forced_sec);
            self.sync_weight_sliders(cx);
        } else {
            if !second_enabled {
                self.weights.secondary = 0.0;
            }
            self.sync_weight_sliders(cx);
            let next = with_added_row(&text, &id, self.weights);
            self.list_input
                .update(cx, |input, cx| input.set_text(next.clone(), cx));
            self.set_active_list_text(next, cx);
        }
        cx.notify();
    }

    fn sync_weight_sliders(&self, cx: &mut App) {
        self.primary_slider
            .update(cx, |s, cx| s.set_value(self.weights.primary, cx));
        self.secondary_slider
            .update(cx, |s, cx| s.set_value(self.weights.secondary, cx));
        self.minimum_slider
            .update(cx, |s, cx| s.set_value(self.weights.minimum, cx));
    }

    fn apply_weight_change(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.selected_mod_id.clone() {
            let current = self.active_list_text().to_owned();
            let next = with_node_weights(&current, &id, self.weights);
            if next != current {
                self.list_input
                    .update(cx, |input, cx| input.set_text(next.clone(), cx));
                self.set_active_list_text(next, cx);
            }
        }
        cx.notify();
    }

    pub(crate) fn set_weight_primary(&mut self, val: f64, cx: &mut Context<Self>) {
        self.weights.primary = val.clamp(0.0, 10.0);
        self.apply_weight_change(cx);
    }

    pub(crate) fn set_weight_secondary(&mut self, val: f64, cx: &mut Context<Self>) {
        self.weights.secondary = val.clamp(0.0, 10.0);
        self.apply_weight_change(cx);
    }

    pub(crate) fn set_weight_minimum(&mut self, val: f64, cx: &mut Context<Self>) {
        self.weights.minimum = val.clamp(0.0, REQUIRED_SLIDER);
        self.apply_weight_change(cx);
    }

    fn clear_saved_lists(&mut self, cx: &mut Context<Self>) {
        self.saved.search_list = Some(String::new());
        self.saved.search_list_fallback = Some(String::new());
        self.list_input
            .update(cx, |input, cx| input.set_text("", cx));
    }

    pub(crate) fn reset_all(&mut self, cx: &mut Context<Self>) {
        self.protected_nodes.clear();
        self.clear_saved_lists(cx);
        self.clear_results();
        self.persist_saved(cx);
        cx.notify();
    }
}
