//! Left-click and context-menu routing for passive tree nodes.

use gpui::Context;
use pob_build::{ClassChange, PassiveAttribute};
use pob_session::edit::tree_choices::TreeChoice;
use pob_session::views::tree::nodes::{NodeChoice, TreeNodeKind, TreeNodeView};
use pob_tree_model::path::accepts_trace_click;

use super::hover::list_path;
use super::weapon_set;
use crate::header::keeps_nodes;
use crate::tabs::tree::choices::attribute::{AttributeTarget, unlocked_attributes};
use crate::tabs::tree::choices::class_click::{ClassClickAction, select_class_of};
use crate::tabs::tree::choices::note::NodeNoteTarget;
use crate::tabs::tree::choices::tattoo::TattooTarget;
use crate::tabs::tree::choices::variant::VariantTarget;
use crate::tabs::tree::overlay::mastery::{
    MasteryTarget, effects_of_other_masteries, free_effects,
};
use crate::tabs::tree::{TreeTab, TreeTabEvent};

impl TreeTab {
    fn active_trace_nodes(&self) -> Option<Vec<u32>> {
        self.pointer
            .trace
            .as_ref()
            .filter(|t| !t.nodes.is_empty())
            .map(|t| t.nodes.clone())
    }

    fn open_variant_modal(&mut self, target: VariantTarget, cx: &mut Context<Self>) {
        let chosen = self
            .tree
            .as_ref()
            .and_then(|t| t.build.overrides.get(&target.node_id))
            .and_then(|ov| ov.variant_effect_id);
        self.choices.variant.open(target, chosen, cx);
        cx.notify();
    }

    /// Routes a left-click on node `id` in allocation mode `mode`.
    pub(crate) fn handle_node_click(&mut self, id: u32, mode: u32, cx: &mut Context<Self>) {
        self.choices.tattoo.target.close();
        let trace_nodes = self.active_trace_nodes();
        if !accepts_trace_click(trace_nodes.as_deref(), id) {
            return;
        }
        if self.try_handle_class_click(id, cx) {
            return;
        }
        let Some(click_info) = self.click_target_info(id, mode, trace_nodes.as_deref(), cx) else {
            return;
        };
        if self.try_handle_choice_click(&click_info, mode, cx) {
            return;
        }
        self.apply_default_click(id, mode, trace_nodes.as_deref(), cx);
    }

    /// Allocates the path to the mastery `id` with the effect `effect_id`.
    pub(crate) fn allocate_mastery(&self, id: u32, effect_id: u32, cx: &mut Context<Self>) {
        let mode = self.alloc_mode;
        let Some(tree) = &self.tree else {
            return;
        };
        let finder = tree.build.finder();
        let Some(path) = list_path(&finder, id, weapon_set(mode)) else {
            return;
        };
        let edits = self.edits();
        edits.allocate(id, path, mode, cx);
        edits.set_mastery(id, effect_id, cx);
    }

    fn try_handle_class_click(&mut self, id: u32, cx: &mut Context<Self>) -> bool {
        let Some(tree) = self.tree.as_ref().filter(|_| self.role.shows_active()) else {
            return false;
        };
        if tree.build.marks.allocated.contains(&id) {
            return false;
        }
        let Some(build) = self.session.read(cx).build().cloned() else {
            return false;
        };
        let Some((node, _)) = tree.build.effective_node(&tree.data, id) else {
            return false;
        };
        let Some(action) = select_class_of(&node, &tree.data.ascendancies, &build) else {
            return false;
        };
        match action {
            ClassClickAction::Bloodline {
                id: blood_id,
                node_id,
            } => {
                self.session.update(cx, |session, cx| {
                    session.set_secondary_ascendancy_with_node(blood_id, Some(node_id), cx);
                });
            }
            ClassClickAction::ClassChange(pending) => {
                if keeps_nodes(&build, pending.class.class_id) {
                    self.session.update(cx, |session, cx| {
                        session.change_class(
                            ClassChange {
                                class: pending.class,
                                connect: false,
                                node_id: pending.node_id,
                            },
                            cx,
                        );
                    });
                } else {
                    cx.emit(TreeTabEvent::RequestClassChange(pending));
                }
            }
        }
        true
    }

    fn click_target_info(
        &self,
        id: u32,
        mode: u32,
        trace_nodes: Option<&[u32]>,
        cx: &Context<Self>,
    ) -> Option<ClickTargetInfo> {
        let tree = self.tree.as_ref()?;
        let marks = &tree.build.marks;
        let allocated = marks.allocated.contains(&id);
        let generation = self.session.read(cx).build_generation();
        let finder = tree.build.finder();
        let ws = weapon_set(mode);
        let path_opt = trace_nodes
            .filter(|t| t.last() == Some(&id))
            .map(<[u32]>::to_vec)
            .or_else(|| finder.path_in(id, ws));
        let blocked = finder.global_block(id, ws).is_some();
        let node = tree.build.effective_node(&tree.data, id).map(|(n, _)| n);
        Some(ClickTargetInfo {
            id,
            allocated,
            generation,
            path_opt,
            blocked,
            node,
        })
    }

    fn try_handle_choice_click(
        &mut self,
        info: &ClickTargetInfo,
        mode: u32,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(node) = info.node.as_ref() else {
            return false;
        };
        if node.kind == TreeNodeKind::Mastery && !info.allocated {
            if let Some(path) = info.path_opt.clone()
                && !info.blocked
                && self.shown_build(cx).is_some()
            {
                let target = MasteryTarget {
                    node_id: info.id,
                    allocated: false,
                    generation: info.generation,
                    path,
                    alloc_mode: mode,
                    edits: self.edits(),
                };
                self.open_mastery(target, cx);
            }
            return true;
        }
        // The tree of a compared build has no node choices but the masteries.
        if !self.role.shows_active() {
            return false;
        }
        if !info.allocated
            && let Some(NodeChoice::Variant { variants }) = node.choice.clone()
        {
            if let Some(path) = info.path_opt.clone()
                && !info.blocked
            {
                self.open_variant_modal(
                    VariantTarget {
                        node_id: info.id,
                        node_name: node.name.clone(),
                        variants,
                        path,
                        mode,
                        generation: info.generation,
                    },
                    cx,
                );
            }
            return true;
        }
        self.try_handle_attribute_click(info, node, mode, cx)
    }

    fn try_handle_attribute_click(
        &mut self,
        info: &ClickTargetInfo,
        node: &TreeNodeView,
        mode: u32,
        cx: &mut Context<Self>,
    ) -> bool {
        let is_attribute = matches!(node.choice, Some(NodeChoice::Attribute));
        if !is_attribute || info.allocated {
            return false;
        }
        if let Some(path) = info.path_opt.clone()
            && !info.blocked
            && let Some(tree) = &self.tree
        {
            let unlocked =
                unlocked_attributes(&tree.data.attribute_options, &tree.build.marks.allocated);
            self.choices.attribute.open(
                AttributeTarget {
                    node_id: info.id,
                    path,
                    mode,
                    generation: info.generation,
                },
                unlocked,
                cx,
            );
            cx.notify();
        }
        true
    }

    fn apply_default_click(
        &self,
        id: u32,
        mode: u32,
        trace_nodes: Option<&[u32]>,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = &self.tree else {
            return;
        };
        let finder = tree.build.finder();
        let Some(click) = finder.click(id, weapon_set(mode), trace_nodes) else {
            return;
        };
        self.edits().node_click(click, mode, cx);
    }

    /// Opens the variant picker of the allocated variant node `id`.
    pub(super) fn open_allocated_variant(&mut self, id: u32, cx: &mut Context<Self>) {
        let Some((node, _)) = self
            .tree
            .as_ref()
            .and_then(|tree| tree.build.effective_node(&tree.data, id))
        else {
            return;
        };
        let Some(NodeChoice::Variant { variants }) = node.choice else {
            return;
        };
        let generation = self.session.read(cx).build_generation();
        self.open_variant_modal(
            VariantTarget {
                node_id: id,
                node_name: node.name,
                variants,
                path: Vec::new(),
                mode: 0,
                generation,
            },
            cx,
        );
    }

    /// Opens the note editor of the `PoE` 2 node `node_id`.
    pub(super) fn open_note_modal(
        &mut self,
        node_id: u32,
        node_name: String,
        cx: &mut Context<Self>,
    ) {
        let generation = self.session.read(cx).build_generation();
        let existing = self
            .session
            .read(cx)
            .build()
            .and_then(|b| b.node_notes.get(&node_id))
            .cloned()
            .unwrap_or_default();
        self.choices.note.open(
            NodeNoteTarget {
                node_id,
                node_name,
                generation,
            },
            &existing,
            cx,
        );
        cx.notify();
    }

    /// Gives the `PoE` 2 attribute node `id` the attribute `attr`. An unallocated node is
    /// allocated with its path, which takes `attr` too.
    pub(super) fn choose_attribute(
        &mut self,
        id: u32,
        attr: PassiveAttribute,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = &self.tree else {
            return;
        };
        if tree.build.marks.allocated.contains(&id) {
            self.session.update(cx, |session, cx| {
                session.make_tree_choice(
                    TreeChoice::NodeAttribute {
                        node_id: id,
                        attribute: attr,
                    },
                    cx,
                );
            });
            return;
        }
        let finder = tree.build.finder();
        let mode = self.alloc_mode;
        if let Some(click) = finder.click(id, weapon_set(mode), None) {
            self.choices.attribute.set_path_attribute(attr);
            self.session.update(cx, |session, cx| {
                session.make_tree_choice(TreeChoice::PathAttribute { attribute: attr }, cx);
            });
            self.edits().node_click(click, mode, cx);
        }
    }

    /// Opens the effect selector of the allocated mastery `node_id`.
    pub(super) fn open_allocated_mastery(&mut self, node_id: u32, cx: &mut Context<Self>) {
        let generation = self.session.read(cx).build_generation();
        let target = MasteryTarget {
            node_id,
            allocated: true,
            generation,
            path: Vec::new(),
            alloc_mode: 0,
            edits: self.edits(),
        };
        self.open_mastery(target, cx);
    }

    /// Opens the mastery selector for `target` when the node has an effect that the other
    /// masteries of the shown build do not take.
    fn open_mastery(&mut self, target: MasteryTarget, cx: &mut Context<Self>) {
        let Some((node, _)) = self
            .tree
            .as_ref()
            .and_then(|tree| tree.build.effective_node(&tree.data, target.node_id))
        else {
            return;
        };
        let taken = self
            .shown_build(cx)
            .map_or_default(|b| effects_of_other_masteries(node.id, &b.mastery_effects));
        self.mastery.open(target, &free_effects(&node, &taken));
        cx.notify();
    }

    /// Opens the tattoo or runegraft picker of the `PoE` 1 node `id`.
    pub(super) fn open_tattoo(
        &mut self,
        id: u32,
        node: &TreeNodeView,
        replaced: bool,
        cx: &mut Context<Self>,
    ) {
        let generation = self.session.read(cx).build_generation();
        let Some(tree) = &self.tree else {
            return;
        };
        let (group_key, all_tattoos) = match node.choice {
            Some(NodeChoice::Tattoo { group }) => (
                format!("group:{group}"),
                tree.data
                    .tattoo_groups
                    .get(group)
                    .cloned()
                    .unwrap_or_default(),
            ),
            _ => (format!("node:{id}"), Vec::new()),
        };
        let icons = self.tattoo_icons(&all_tattoos);
        self.choices.tattoo.open(
            TattooTarget {
                node_id: id,
                group_key,
                replaced,
                all_tattoos,
                icons,
                generation,
            },
            cx,
        );
        cx.notify();
    }
}

struct ClickTargetInfo {
    id: u32,
    allocated: bool,
    generation: u64,
    path_opt: Option<Vec<u32>>,
    blocked: bool,
    node: Option<TreeNodeView>,
}
