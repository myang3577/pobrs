//! Async catalog, seed search, fallback weight generation, and seed apply operations for
//! [`TimelessFinderEntity`].

use gpui::Context;
use pob_build::{
    ApplyTimelessSeedRequest, CancelToken, TimelessFallbackWeightsRequest,
    TimelessSeedSearchRequest,
};

use super::saved::{MILITANT_FAITH, RECLAIMED_MALEVOLENCE};
use super::search_list::{format_search_list, parse_search_list, valid_filter};
use super::state::{PendingOp, SearchListTab, TimelessFinderEntity};
use crate::session::{CancelableTask, EditOutcome};

impl TimelessFinderEntity {
    pub(crate) fn load_catalog(&mut self, cx: &mut Context<Self>) {
        self.catalog_req_id = self.catalog_req_id.wrapping_add(1);
        let req_id = self.catalog_req_id;
        let jewel_type = self.jewel_type;
        self.catalog_pending = true;
        self.catalog_error = None;
        let query = self.session.read(cx).query(
            move |session| session.timeless_finder_catalog(jewel_type),
            cx,
        );
        self.catalog_task = Some(cx.spawn(async move |this, cx| {
            let outcome = query.await;
            let _ = this.update(cx, |state, cx| {
                if state.catalog_req_id != req_id {
                    return;
                }
                state.catalog_pending = false;
                match outcome {
                    Ok(catalog) => {
                        state.catalog = Some(catalog);
                        state.catalog_error = None;
                        state.sync_catalog_selects(cx);
                    }
                    Err(err) => {
                        state.catalog_error = Some(err.to_string());
                    }
                }
                cx.notify();
            });
        }));
    }

    pub(crate) fn generate_fallback(&mut self, cx: &mut Context<Self>) {
        let mode_idx = self
            .saved
            .fallback_weight_mode
            .and_then(|m| m.checked_sub(1))
            .map_or(0, |m| m as usize);
        let stat = self
            .fallback_stats
            .get(mode_idx)
            .map_or("FullDPS", |(_, s)| s.as_str())
            .to_owned();
        let jewel_type = self.jewel_type;
        self.fallback_req_id = self.fallback_req_id.wrapping_add(1);
        let req_id = self.fallback_req_id;
        self.fallback_pending = true;
        self.fallback_error = None;
        let req = TimelessFallbackWeightsRequest { jewel_type, stat };
        let query = self
            .session
            .read(cx)
            .query(move |session| session.timeless_fallback_weights(&req), cx);
        self.fallback_task = Some(cx.spawn(async move |this, cx| {
            let outcome = query.await;
            let _ = this.update(cx, |state, cx| {
                if state.fallback_req_id != req_id {
                    return;
                }
                state.fallback_pending = false;
                match outcome {
                    Ok(weights) => {
                        if state.jewel_type == jewel_type {
                            let text = format_search_list(&weights);
                            state.saved.search_list_fallback = Some(text.clone());
                            if state.active_tab == SearchListTab::Fallback {
                                state
                                    .list_input
                                    .update(cx, |input, cx| input.set_text(text, cx));
                            }
                            state.persist_saved(cx);
                        }
                    }
                    Err(err) => {
                        state.fallback_error = Some(err.to_string());
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Builds a valid [`TimelessSeedSearchRequest`] when all prerequisites are met.
    #[must_use]
    pub(crate) fn search_request(&self) -> Option<TimelessSeedSearchRequest> {
        if self.catalog_pending || self.catalog_error.is_some() {
            return None;
        }
        let catalog = self.catalog.as_ref()?;
        let conqueror = self.current_conqueror()?;
        if !conqueror.lut_available {
            return None;
        }
        let socket = self.current_socket()?;
        let (filters, unweighted_desired_ids) = parse_search_list(
            self.desired_text(),
            &catalog.searchable_mods,
            self.jewel_type,
        );
        let (fallback_filters, _) = parse_search_list(
            self.fallback_text(),
            &catalog.searchable_mods,
            self.jewel_type,
        );
        if filters.is_empty() && fallback_filters.is_empty() && unweighted_desired_ids.is_empty() {
            return None;
        }
        if !filters.iter().all(valid_filter) || !fallback_filters.iter().all(valid_filter) {
            return None;
        }
        let protected_nodes = if self.allocated_only
            && matches!(self.jewel_type, MILITANT_FAITH | RECLAIMED_MALEVOLENCE)
        {
            self.protected_nodes.clone()
        } else {
            Vec::new()
        };
        Some(TimelessSeedSearchRequest {
            jewel_type: self.jewel_type,
            socket_node_id: socket.node_id,
            conqueror: conqueror.name.clone(),
            filters,
            unweighted_desired_ids,
            fallback_filters,
            allocated_only: self.allocated_only,
            node_distance: self.node_distance,
            protected_nodes,
            total_minimum_weight: self.total_min_weight,
        })
    }

    pub(crate) fn run_search(&mut self, cx: &mut Context<Self>) {
        let Some(request) = self.search_request() else {
            return;
        };
        self.op_req_id = self.op_req_id.wrapping_add(1);
        let req_id = self.op_req_id;
        self.set_op_pending(Some(PendingOp::Search), cx);
        self.op_error = None;
        self.searched = Some(request.clone());
        self.result = None;
        self.added_seeds.clear();
        let cancel = CancelToken::new();
        let token = cancel.clone();
        let query = self.session.read(cx).query(
            move |session| session.find_timeless_seeds(&request, &token),
            cx,
        );
        let task = cx.spawn(async move |this, cx| {
            let outcome = query.await;
            let _ = this.update(cx, |state, cx| {
                if state.op_req_id != req_id {
                    return;
                }
                state.set_op_pending(None, cx);
                match outcome {
                    Ok(res) => state.result = Some(res),
                    Err(err) => state.op_error = Some(err.to_string()),
                }
                cx.notify();
            });
        });
        self.op_task = Some(CancelableTask::new(cancel, task));
        cx.notify();
    }

    pub(crate) fn apply_seed(&mut self, seed: u32, cx: &mut Context<Self>) {
        if self.added_seeds.contains(&seed) || self.op_pending.is_some() {
            return;
        }
        let Some(searched) = self.searched.clone() else {
            return;
        };
        let request = ApplyTimelessSeedRequest {
            jewel_type: searched.jewel_type,
            socket_node_id: searched.socket_node_id,
            seed,
            conqueror: searched.conqueror,
            socket_jewel: self.saved.socket_allocate,
            devotion_variants: [self.saved.devotion_variant1, self.saved.devotion_variant2],
        };
        self.op_req_id = self.op_req_id.wrapping_add(1);
        let req_id = self.op_req_id;
        self.set_op_pending(Some(PendingOp::Apply), cx);
        self.op_error = None;
        self.op_task = None;
        let finder = cx.entity().downgrade();
        self.session.update(cx, |session, cx| {
            session.run_edit_then(
                move |session| session.apply_timeless_seed(&request),
                move |outcome, session, cx| {
                    let shown = finder.update(cx, |state, cx| {
                        state.finish_apply(req_id, seed, &outcome, cx);
                    });
                    // A closed Finder cannot show the error, so the banner shows it.
                    if shown.is_err()
                        && let EditOutcome::Failed(message) = outcome
                    {
                        session.set_error(message, cx);
                    }
                },
                cx,
            );
        });
        cx.notify();
    }

    /// Records the end of the seed apply `req_id`. The session already holds the edited build.
    fn finish_apply(
        &mut self,
        req_id: u64,
        seed: u32,
        outcome: &EditOutcome,
        cx: &mut Context<Self>,
    ) {
        if self.op_req_id != req_id {
            return;
        }
        self.set_op_pending(None, cx);
        match outcome {
            EditOutcome::Applied => {
                self.added_seeds.insert(seed);
            }
            EditOutcome::Failed(message) => self.op_error = Some(message.clone()),
            EditOutcome::Dropped => {}
        }
        cx.notify();
    }
}
