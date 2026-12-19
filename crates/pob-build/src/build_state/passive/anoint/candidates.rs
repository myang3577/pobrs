//! Evaluates candidate anoints on worker-local copies of the build.

use super::power_stat::{ResolvedBaselines, read_resolved};
use super::{
    AMULET_SLOT, ANOINT_PLACEHOLDER, AnointRankingSnapshot, AnointTarget, CandidateRow, TargetMode,
};
use crate::build_state::items::{assign_item_slot, rewrite_item_anoint};
use crate::evaluate::{evaluate_parallel, evaluate_summary};
use crate::{BuildError, CancelToken};
use pob_core::build_xml::BuildDocument;
use pob_data_gen::tree::TreeNode;

impl AnointRankingSnapshot {
    fn init_worker_doc(&self, target: &AnointTarget) -> BuildDocument {
        let mut doc = self.doc.clone();
        match &target.mode {
            TargetMode::Template {
                template_item,
                item_index,
                synthetic_slot: true,
            } => {
                doc.items.push(template_item.clone());
                assign_item_slot(&mut doc, AMULET_SLOT, template_item.id);
                debug_assert_eq!(doc.items.len().saturating_sub(1), *item_index);
            }
            TargetMode::Template {
                template_item,
                item_index,
                synthetic_slot: false,
            } => {
                doc.items[*item_index] = template_item.clone();
            }
            TargetMode::Rewrite { .. } => {}
        }
        doc
    }

    pub(super) fn evaluate_rows<'a>(
        &self,
        target: &AnointTarget,
        candidates: &[&'a TreeNode],
        baselines: &ResolvedBaselines,
        workers: usize,
        cancel: &CancelToken,
    ) -> Result<Vec<CandidateRow<'a>>, BuildError> {
        cancel.check()?;
        let rows = evaluate_parallel(
            candidates,
            workers,
            || self.init_worker_doc(target),
            |doc, &node| {
                if cancel.is_canceled() {
                    return None;
                }
                self.evaluate_candidate(doc, target, node, baselines)
            },
        );
        cancel.check()?;
        Ok(rows)
    }

    fn evaluate_candidate<'a>(
        &self,
        doc: &mut BuildDocument,
        target: &AnointTarget,
        node: &'a TreeNode,
        baselines: &ResolvedBaselines,
    ) -> Option<CandidateRow<'a>> {
        match &target.mode {
            TargetMode::Template {
                template_item,
                item_index,
                ..
            } => {
                doc.items[*item_index].text =
                    template_item
                        .text
                        .replacen(ANOINT_PLACEHOLDER, &node.name, 1);
            }
            TargetMode::Rewrite {
                base_item,
                item_index,
            } => {
                doc.items[*item_index] = rewrite_item_anoint(
                    doc.game,
                    base_item,
                    Some(&self.game_data.data),
                    self.anoint,
                    Some(&node.name),
                );
            }
        }
        let after = evaluate_summary(doc, &self.game_data).ok()?;
        Some(CandidateRow {
            node,
            after: read_resolved(&after, baselines),
        })
    }
}
