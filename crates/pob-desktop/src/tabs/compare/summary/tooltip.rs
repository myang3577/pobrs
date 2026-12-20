//! The tooltip of a `Tree` or `Item` row of the Compare Power Report: the passive node card or the
//! item card, at the pointer as upstream `ComparePowerReportListControl:AddValueTooltip` draws it.
//! Each card shows the stat changes of the active build: of allocating the node, or of equipping
//! the item in each slot that it fits. In the lower half of the window it opens upward, so that it
//! stays in view.

use std::collections::HashMap;
use std::sync::Arc;

use gpui::{
    Anchor, AnyElement, Context, IntoElement, Task, Window, anchored, deferred, div, point,
    prelude::*, px,
};
use pob_build::{ComparePowerCategory, ComparePowerRow, ComparedItem, NodeDiffPreview};
use pob_core::Game;
use pob_data_gen::assets::GameAssetManifest;
use pob_session::BuildView;
use pob_session::views::tree::nodes::{TreeNodeView, tree_node_view};
use rubigo::layers;

use super::CompareSummary;
use super::report::has_tooltip;
use crate::assets::item_art::card_manifests;
use crate::tabs::compare::item_diffs::{DiffBuild, ItemDiffsRequest};
use crate::widgets::item_card::ItemCardView;
use crate::widgets::passive_tooltip::{HeaderSlices, PassiveTooltip};

/// Gap between the pointer and the tooltip.
const GAP: f32 = 12.;
/// Most width of the tooltip (`26rem`).
const MAX_WIDTH: f32 = 416.;

/// The passive node views of the report rows, loaded on the first hover of each node, and the
/// stat changes of allocating each node in the active build.
#[derive(Default)]
pub(super) struct NodeViews {
    loaded: HashMap<u32, Option<TreeNodeView>>,
    manifest: Option<Arc<GameAssetManifest>>,
    task: Option<Task<()>>,
    /// The revision of the active build that `previews` belong to.
    preview_revision: u64,
    previews: HashMap<u32, Option<NodeDiffPreview>>,
    preview_task: Option<Task<()>>,
}

/// The raw text of an item of the compared build by its ID.
fn compared_item_raw(compared: &BuildView, item_id: u32) -> Option<&str> {
    compared
        .all_items
        .iter()
        .find(|item| item.id == item_id)
        .map(|item| item.raw.as_str())
        .or_else(|| {
            compared
                .jewel_items
                .iter()
                .find(|jewel| jewel.id == item_id)
                .map(|jewel| jewel.raw.as_str())
        })
}

impl CompareSummary {
    /// Loads the view of `node_id` of the tree of `game` once.
    fn load_node(&mut self, game: Game, node_id: u32, cx: &mut Context<Self>) {
        if self.node_views.loaded.contains_key(&node_id) || self.node_views.task.is_some() {
            return;
        }
        let query = self.model.read(cx).session().read(cx).query(
            move |session| {
                let view = session.with_game_tree(game, |_, tree| {
                    tree.node(node_id)
                        .map(|node| tree_node_view(tree, node, (0.0, 0.0)))
                })?;
                Ok((view.flatten(), session.assets().game_asset_manifest(game)?))
            },
            cx,
        );
        self.node_views.task = Some(cx.spawn(async move |summary, cx| {
            let result = query.await;
            let _ = summary.update(cx, |summary, cx| {
                let views = &mut summary.node_views;
                views.task = None;
                let (view, manifest) = result.unwrap_or((None, None));
                views.loaded.insert(node_id, view);
                views.manifest = views.manifest.take().or(manifest);
                cx.notify();
            });
        }));
    }

    /// Calculates the stat changes of allocating `node_id` alone in the active build once for
    /// each revision of the build.
    fn load_node_preview(&mut self, node_id: u32, cx: &mut Context<Self>) {
        let session = self.model.read(cx).session().clone();
        let revision = session.read(cx).build_revision();
        let views = &mut self.node_views;
        if views.preview_revision != revision {
            views.preview_revision = revision;
            views.previews.clear();
            views.preview_task = None;
        }
        if views.previews.contains_key(&node_id) || views.preview_task.is_some() {
            return;
        }
        let query = session
            .read(cx)
            .query(move |session| session.preview_node_alone(node_id, 0), cx);
        views.preview_task = Some(cx.spawn(async move |summary, cx| {
            let preview = query.await.ok();
            let _ = summary.update(cx, |summary, cx| {
                let views = &mut summary.node_views;
                if views.preview_revision == revision {
                    views.preview_task = None;
                    views.previews.insert(node_id, preview);
                    cx.notify();
                }
            });
        }));
    }

    /// The stat changes of allocating `node_id` in the active build, once they are calculated.
    #[cfg(test)]
    pub(crate) fn node_preview(&self, node_id: u32) -> Option<&NodeDiffPreview> {
        self.node_views.previews.get(&node_id)?.as_ref()
    }

    fn card(
        &mut self,
        row: &ComparePowerRow,
        compared: &BuildView,
        game: Game,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        match (row.category, row.node_id, row.item_id) {
            (ComparePowerCategory::Tree, Some(node_id), _) => {
                self.load_node(game, node_id, cx);
                self.load_node_preview(node_id, cx);
                let node = self.node_views.loaded.get(&node_id)?.clone()?;
                let manifest = self.node_views.manifest.clone();
                let header = manifest
                    .as_deref()
                    .and_then(|manifest| HeaderSlices::of(manifest, &node, false));
                let preview = self.node_views.previews.get(&node_id).cloned().flatten();
                Some(
                    PassiveTooltip::new(node)
                        .header(header)
                        .manifest(manifest)
                        .preview(preview)
                        .into_any_element(),
                )
            }
            (ComparePowerCategory::Item, _, Some(item_id)) => {
                let raw = compared_item_raw(compared, item_id)?.to_owned();
                let session = self.model.read(cx).session().clone();
                let request = ItemDiffsRequest {
                    build: DiffBuild::Active,
                    item: ComparedItem::Text(raw.clone()),
                    revision: session.read(cx).build_revision(),
                };
                self.item_diffs.load(
                    &request,
                    &session,
                    |summary: &mut Self| &mut summary.item_diffs,
                    cx,
                );
                let (manifest, art) =
                    card_manifests(session.read(cx).build_session(), game, &raw, None, None);
                Some(
                    ItemCardView::new(raw, None)
                        .id("compare-power-item-card")
                        .manifest(manifest)
                        .item_art(art)
                        .diffs(self.item_diffs.sections(&request))
                        .into_any_element(),
                )
            }
            _ => None,
        }
    }

    /// The tooltip of the hovered row, if it has one.
    pub(super) fn render_tooltip(
        &mut self,
        primary: &BuildView,
        compared: &BuildView,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let hovered = self.hovered.as_ref()?;
        let position = hovered.position;
        let row = self.shown_rows(primary).into_iter().nth(hovered.row)?;
        if !has_tooltip(&row) {
            return None;
        }
        let card = self.card(&row, compared, primary.game, cx)?;
        let window_height = window.viewport_size().height;
        let (corner, offset) = if position.y < window_height / 2. {
            (Anchor::TopLeft, point(px(GAP), px(GAP)))
        } else {
            (Anchor::BottomLeft, point(px(GAP), px(-GAP)))
        };
        Some(
            deferred(
                anchored()
                    .anchor(corner)
                    .position(position + offset)
                    .snap_to_window()
                    .child(
                        div()
                            .debug_selector(|| "compare-power-tooltip".to_owned())
                            .max_w(px(MAX_WIDTH))
                            .child(card),
                    ),
            )
            .with_priority(layers::TOOLTIP)
            .into_any_element(),
        )
    }
}
