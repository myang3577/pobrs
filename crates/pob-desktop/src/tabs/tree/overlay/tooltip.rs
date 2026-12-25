//! Hover passive tooltip assembly for [`TreeTab`].

use gpui::{
    AnyElement, App, Bounds, Context, EntityId, IntoElement, ParentElement, Pixels,
    Point as GpuiPoint, Window, anchored, deferred, point, px, size,
};
use pob_core::Game;
use pob_session::views::tree::nodes::{TreeNodeKind, TreeNodeView};
use pob_session::{BuildSession, BuildView};
use pob_tree_model::camera::Camera;
use pob_tree_model::layout::GraphNode;
use pob_tree_model::path::locked::{locked_nodes, missing_unlock_nodes};
use pob_tree_model::radii::NodeRadii;

use super::choice_popup::effects_of_other_masteries;
use crate::tabs::tree::TreeTab;
use crate::tabs::tree::canvas::DeferredMove;
use crate::tabs::tree::interaction::weapon_set;
use crate::widgets::item_card::socket_radius_attributes;
use crate::widgets::keywords::{LockStep, TooltipCard, TooltipLock};
use crate::widgets::passive_tooltip::columns::tooltip_max_height;
use crate::widgets::passive_tooltip::{HeaderSlices, JewelCardData, NodeNoteState, PassiveTooltip};

const TOOLTIP_OFFSET: f32 = 14.0;
const TOOLTIP_MARGIN: f32 = 8.0;

/// Frozen passive tooltip payload and pointer anchor while Alt locks it in place.
#[derive(Clone)]
pub(crate) struct LockedTreeTooltip {
    /// The tree view, since two builds can show the same node.
    pub(crate) view: EntityId,
    pub(crate) pointer: GpuiPoint<Pixels>,
    pub(crate) tooltip: PassiveTooltip,
}

impl TooltipCard for LockedTreeTooltip {
    fn id(&self) -> String {
        format!("passive-{}-{}", self.view, self.tooltip.node_id())
    }

    fn card(&self, _: &mut Window, _: &mut App) -> Option<AnyElement> {
        Some(self.tooltip.clone().into_any_element())
    }
}

/// The Alt-lock of the tooltip of a tree view, and the pointer event that waits for its release.
pub(crate) type LockState<'a> = (
    &'a mut TooltipLock<LockedTreeTooltip>,
    &'a mut Option<DeferredMove>,
);

/// The window position of the pointer, and the tooltip of the node there.
pub(crate) type HoveredTooltip = (GpuiPoint<Pixels>, PassiveTooltip);

/// A view of a passive tree with the tooltip of its hovered node, which Alt locks in place.
pub(crate) trait NodeTooltip: Sized + 'static {
    fn lock_state(&mut self) -> LockState<'_>;

    /// Whether the view shows no tooltip now, such as under a modal dialog.
    fn hides_tooltip(&self) -> bool;

    /// The pointer and the tooltip of the hovered node.
    fn hovered_tooltip(&mut self, cx: &mut Context<Self>) -> Option<HoveredTooltip>;

    /// Applies the last pointer event observed while the tooltip was Alt-locked.
    fn apply_deferred_move(&mut self, window: &Window, cx: &mut Context<Self>);

    /// The tooltip of the hovered node, unless a tap just pinned it.
    fn live_tooltip(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<LockedTreeTooltip> {
        let live = self
            .hovered_tooltip(cx)
            .map(|(pointer, tooltip)| LockedTreeTooltip {
                view: cx.entity_id(),
                pointer,
                tooltip,
            });
        let hidden = self.lock_state().0.hides_live(live.as_ref(), window, cx);
        live.filter(|_| !hidden)
    }

    /// Synchronizes the tooltip's Alt-lock with `window` and reconciles any deferred pointer event
    /// once the lock releases. Returns whether the tooltip is locked.
    fn sync_tooltip_lock(&mut self, window: &Window, cx: &mut Context<Self>) -> bool {
        if self.hides_tooltip() {
            let (lock, deferred_move) = self.lock_state();
            lock.clear();
            *deferred_move = None;
            return false;
        }
        match self.lock_state().0.step(window, cx) {
            LockStep::Capture => {
                let live = self.live_tooltip(window, cx);
                self.lock_state().0.capture(live, cx)
            }
            LockStep::Locked => true,
            LockStep::Unlocked => {
                self.apply_deferred_move(window, cx);
                false
            }
            LockStep::Idle => false,
        }
    }

    /// The locked tooltip, else the live one. A locked tooltip occludes the elements behind it, so
    /// that the pointer can enter it and hover its keywords.
    fn render_tooltip(&mut self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let locked = self.sync_tooltip_lock(window, cx);
        if self.hides_tooltip() {
            return None;
        }
        let (lock, _) = self.lock_state();
        if locked && let Some(frozen) = lock.locked() {
            let card = lock.frame(frozen.tooltip.clone());
            return Some(beside_pointer(frozen.pointer, card));
        }
        if lock.blocked_by_other(window, cx) {
            return None;
        }
        let live = self.live_tooltip(window, cx)?;
        Some(beside_pointer(live.pointer, live.tooltip))
    }
}

/// `tooltip` below and right of the pointer at the window position `pointer`, kept inside the
/// window, above the other layers.
pub(crate) fn beside_pointer(pointer: GpuiPoint<Pixels>, tooltip: impl IntoElement) -> AnyElement {
    let at = pointer + point(px(TOOLTIP_OFFSET), px(TOOLTIP_OFFSET));
    deferred(
        anchored()
            .position(at)
            .snap_to_window_with_margin(px(TOOLTIP_MARGIN))
            .child(tooltip),
    )
    .with_priority(rubigo::layers::TOOLTIP)
    .into_any_element()
}

/// The bounds in the window of `node`, on a canvas at the window position `origin`.
pub(crate) fn node_bounds(
    origin: GpuiPoint<Pixels>,
    camera: Camera,
    node: &GraphNode,
    radii: &NodeRadii,
) -> Bounds<Pixels> {
    let center = camera.project(node.position);
    let diameter = 2. * radii.of(node.kind) * camera.scale;
    #[expect(clippy::cast_possible_truncation, reason = "view pixels fit f32")]
    let (center, diameter) = (
        point(px(center.x as f32), px(center.y as f32)),
        px(diameter as f32),
    );
    Bounds::centered_at(origin + center, size(diameter, diameter))
}

impl NodeTooltip for TreeTab {
    fn lock_state(&mut self) -> LockState<'_> {
        (&mut self.tooltip_lock, &mut self.pointer.deferred_move)
    }

    fn hides_tooltip(&self) -> bool {
        self.has_open_modal() || self.socket_popover.is_open() || self.choice_popup.is_open()
    }

    fn apply_deferred_move(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.follow_deferred_move(window, cx);
    }

    fn hovered_tooltip(&mut self, cx: &mut Context<Self>) -> Option<HoveredTooltip> {
        let tree = self.tree.as_ref()?;
        let hover = self.pointer.hover.as_ref()?;
        let (node, replaced, compare_only) =
            if let Some((node, replaced)) = tree.build.effective_node(&tree.data, hover.node) {
                (node, replaced, false)
            } else {
                let node = tree.build.compare_only_nodes.get(&hover.node).cloned()?;
                (node, false, true)
            };

        if self.pointer.held_ctrl || (self.pointer.held_shift && node.kind == TreeNodeKind::Socket)
        {
            return None;
        }
        if !compare_only {
            let locked = locked_nodes(&tree.build.graph, &tree.build.marks.allocated, false);
            if locked.contains(&node.id) && !tree.build.marks.allocated.contains(&node.id) {
                return None;
            }
        }

        let pointer = hover.window_position;
        let path_length = hover.path_length;
        let traced_nodes = hover.traced_nodes;
        let tooltip = if compare_only {
            self.build_compare_only_tooltip(node, cx)?
        } else {
            self.build_passive_tooltip(node, replaced, path_length, traced_nodes, cx)?
        };

        Some((pointer, tooltip))
    }
}

impl TreeTab {
    fn build_passive_tooltip(
        &mut self,
        node: TreeNodeView,
        replaced: bool,
        path_length: usize,
        traced_nodes: Option<usize>,
        cx: &mut Context<Self>,
    ) -> Option<PassiveTooltip> {
        let tree = self.tree.as_ref()?;
        let game = tree.data.game;
        let build = self.shown_build(cx).cloned();
        let (mastery_effect, compared_mastery_effect, taken_mastery_ids) =
            self.mastery_tooltip_info(build.as_ref(), &node);
        let session = self.session.read(cx).build_session();
        let manifest = session.assets().game_asset_manifest(game).ok().flatten();
        let header = manifest
            .as_ref()
            .and_then(|m| HeaderSlices::of(m, &node, mastery_effect.is_some()));
        let art = tree
            .data
            .art
            .as_deref()
            .map(|art| (art, &*tree.data.pixmaps));
        let recipe = self
            .sprite_icons
            .ingredients(&node.recipe, manifest.as_deref(), art);

        let timeless = tree.build.marks.annotations.timeless.get(&node.id).cloned();
        let (thresholds, start_distance) = socket_annotations(build.as_ref(), node.id);
        let (is_allocated_socket, socketed_jewel) =
            socket_jewel_info(session, build.as_ref(), node.kind, node.id);
        let radius_attributes = build
            .as_ref()
            .and_then(|build| socket_radius_attributes(build, node.id));
        let finder = tree.build.finder();
        let global_block = finder.global_block(node.id, weapon_set(self.alloc_mode));
        let missing_unlock =
            missing_unlock_nodes(&tree.build.graph, &tree.build.marks.allocated, node.id);
        let without_path = finder.allocates_without_path(node.id);
        let node_note = node_note_state(game, build.as_ref(), node.id);
        let compared_socket = self.compared_socket(node.id, cx);
        let gold_per_node = build
            .as_ref()
            .and_then(|b| b.allocation_counts.as_ref())
            .map_or(0, |counts| counts.gold_per_node(node.ascendancy));
        let granted_skills = self.tooltip_granted_skills(game, &node, cx);
        let only_weapon_set_warning = node.only_weapon_set && self.alloc_mode == 0;
        let max_height = self.tooltip_max_height();

        Some(
            PassiveTooltip::new(node)
                .replaced(replaced)
                .header(header)
                .manifest(manifest)
                .recipe(recipe)
                .mastery_effect(mastery_effect)
                .compared_mastery_effect(compared_mastery_effect)
                .taken_mastery_effect_ids(taken_mastery_ids)
                .timeless(timeless)
                .threshold_attributes(thresholds)
                .start_distance(start_distance)
                .path_length(path_length)
                .without_path(without_path)
                .traced_nodes(traced_nodes)
                .preview(self.diff.preview().cloned())
                .alone(self.diff.alone().cloned())
                .gold_per_node(gold_per_node)
                .global_block(global_block)
                .only_weapon_set_warning(only_weapon_set_warning)
                .missing_unlock_nodes(missing_unlock)
                .note(node_note)
                .allocated_socket(
                    is_allocated_socket,
                    build.is_some() && self.role.shows_active(),
                )
                .socketed_jewel(socketed_jewel)
                .radius_attributes(radius_attributes)
                .compared_socket(compared_socket)
                .granted_skills(granted_skills)
                .max_height(max_height),
        )
    }

    fn build_compare_only_tooltip(
        &self,
        node: TreeNodeView,
        cx: &Context<Self>,
    ) -> Option<PassiveTooltip> {
        let tree = self.tree.as_ref()?;
        let manifest = self
            .session
            .read(cx)
            .build_session()
            .assets()
            .game_asset_manifest(tree.data.game)
            .ok()
            .flatten();
        let header = manifest
            .as_ref()
            .and_then(|m| HeaderSlices::of(m, &node, false));
        let compared_socket = self.compared_socket(node.id, cx);
        Some(
            PassiveTooltip::new(node)
                .compare_only(true)
                .header(header)
                .manifest(manifest)
                .compared_socket(compared_socket)
                .max_height(self.tooltip_max_height()),
        )
    }

    fn tooltip_max_height(&self) -> Option<f32> {
        (self.view.size.height > 100.0).then(|| {
            #[expect(clippy::cast_possible_truncation, reason = "Stage height fits f32.")]
            let h = self.view.size.height as f32;
            tooltip_max_height(h)
        })
    }

    fn mastery_tooltip_info(
        &self,
        build: Option<&BuildView>,
        node: &TreeNodeView,
    ) -> (
        Option<pob_session::views::tree::nodes::MasteryEffectView>,
        Option<pob_session::views::tree::nodes::MasteryEffectView>,
        Vec<u32>,
    ) {
        let active = build
            .and_then(|b| b.mastery_effects.get(&node.id))
            .and_then(|id| node.mastery_effects.iter().find(|e| e.id == *id))
            .cloned();
        let compared = self
            .compared_mastery(node.id)
            .and_then(|id| node.mastery_effects.iter().find(|e| e.id == id))
            .cloned();
        let taken = build
            .filter(|_| node.kind == TreeNodeKind::Mastery)
            .map_or_default(|b| effects_of_other_masteries(node.id, &b.mastery_effects));
        (active, compared, taken)
    }

    fn tooltip_granted_skills(
        &mut self,
        game: Game,
        node: &TreeNodeView,
        cx: &mut Context<Self>,
    ) -> Vec<(String, crate::widgets::gem_tooltip::GemTooltipState)> {
        if node.granted_skills.is_empty() {
            return Vec::new();
        }
        self.diff.granted_skill_states(
            game,
            &node.granted_skills,
            &self.session,
            |t: &mut Self| &mut t.diff,
            cx,
        )
    }
}

fn node_note_state(game: Game, build: Option<&BuildView>, node_id: u32) -> NodeNoteState {
    if game != Game::Poe2 {
        return NodeNoteState::Unsupported;
    }
    NodeNoteState::Supported(build.and_then(|b| b.node_notes.get(&node_id)).cloned())
}

fn socket_annotations(
    build: Option<&BuildView>,
    node_id: u32,
) -> (Vec<pob_core::tree_annotations::ThresholdAttribute>, u32) {
    let thresholds = build
        .and_then(|b| {
            b.tree_annotations
                .threshold_sockets
                .iter()
                .find(|s| s.socket_id == node_id)
                .map(|s| s.attributes.clone())
        })
        .unwrap_or_default();
    let distance = build
        .and_then(|b| {
            b.tree_annotations
                .class_start_paths
                .iter()
                .find(|p| p.socket_id == node_id)
                .map(|p| p.distance)
        })
        .unwrap_or(0);
    (thresholds, distance)
}

fn socket_jewel_info(
    session: &BuildSession,
    build: Option<&BuildView>,
    kind: TreeNodeKind,
    node_id: u32,
) -> (bool, Option<JewelCardData>) {
    if kind != TreeNodeKind::Socket {
        return (false, None);
    }
    let allocated = build.is_some_and(|b| b.jewel_sockets.iter().any(|s| s.node_id == node_id));
    let jewel = build.and_then(|b| {
        let item_id = b
            .jewel_sockets
            .iter()
            .find(|s| s.node_id == node_id)?
            .item_id?;
        JewelCardData::of(session, b, item_id)
    });
    (allocated, jewel)
}
