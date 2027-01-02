//! The popup of a clicked node with options: the effects of a mastery, the attributes of a `PoE` 2
//! attribute node, or the variants of a `PoE` 2 multiple-choice node. A click on an option
//! allocates the path to the node and gives the node the option.

use std::collections::BTreeMap;
use std::time::Duration;

use gpui::{AnyElement, Context, IntoElement, Task, Window};
use pob_build::{NodeDiffPreview, PassiveAttribute};
use pob_session::edit::tree_choices::{TreeChoice, TreeChoicePreview};
use pob_session::views::tree::nodes::{
    MasteryEffectView, NodeChoice, NodeVariantView, TreeNodeKind, TreeNodeView,
};
use pob_tree_model::overlay::CenterAscendancy;
use rubigo::Theme;

use super::tooltip::node_bounds;
use crate::tabs::tree::choices::attribute::unlocked_attributes;
use crate::tabs::tree::interaction::weapon_set;
use crate::tabs::tree::{LoadedTree, TreeTab};
use crate::widgets::passive_tooltip::HeaderSlices;
use crate::widgets::passive_tooltip::choice_popup::{
    ChoiceArt, ChoiceLine, ChoicePopup, ChoiceRow, ChoiceState,
};
use crate::widgets::stat_deltas::render_stat_diff_section;

const PREVIEW_DEBOUNCE: Duration = Duration::from_millis(80);

/// Returns all mastery effect IDs currently allocated on masteries other than `node_id`.
#[must_use]
pub(crate) fn effects_of_other_masteries(
    node_id: u32,
    mastery_effects: &BTreeMap<u32, u32>,
) -> Vec<u32> {
    mastery_effects
        .iter()
        .filter(|&(&id, _)| id != node_id)
        .map(|(_, &effect_id)| effect_id)
        .collect()
}

/// What an option gives its node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Choice {
    /// The effect of a mastery.
    Mastery(u32),
    /// The attribute of an attribute node.
    Attribute(PassiveAttribute),
    /// The effect of a variant.
    Variant(u32),
}

/// The path to an unallocated node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ChoicePath {
    pub(crate) nodes: Vec<u32>,
    /// The allocation mode of the click.
    pub(crate) mode: u32,
    /// Whether the user traced the path.
    pub(crate) traced: bool,
}

/// The node of the open popup and its options.
struct ChoiceTarget {
    node_id: u32,
    name: String,
    art: ChoiceArt,
    choices: Vec<Choice>,
    rows: Vec<ChoiceRow>,
    /// `None` when the node is allocated.
    path: Option<ChoicePath>,
    /// Whether the popup hangs on the copy of the node in the center of the tree.
    in_center: bool,
    /// The build generation of the popup.
    generation: u64,
}

/// The stat changes of the hovered mastery effect.
struct EffectPreview {
    effect_id: u32,
    diff: Option<NodeDiffPreview>,
    _task: Task<()>,
}

/// The open popup of a node with options.
#[derive(Default)]
pub(crate) struct ChoicePopupState {
    target: Option<ChoiceTarget>,
    preview: Option<EffectPreview>,
}

impl ChoicePopupState {
    /// Whether the popup is open.
    #[must_use]
    pub(crate) const fn is_open(&self) -> bool {
        self.target.is_some()
    }

    /// The path to the node of the popup, when the user traced it.
    pub(crate) fn traced_path(&self) -> Option<&[u32]> {
        let path = self.target.as_ref()?.path.as_ref()?;
        path.traced.then_some(path.nodes.as_slice())
    }

    /// Closes the popup. Returns whether it was open.
    pub(crate) fn close(&mut self) -> bool {
        self.preview = None;
        self.target.take().is_some()
    }
}

fn lines<'a>(
    stats: impl IntoIterator<Item = (usize, &'a String)>,
    unsupported: &[usize],
) -> Vec<ChoiceLine> {
    stats
        .into_iter()
        .map(|(index, line)| ChoiceLine {
            text: line.clone(),
            supported: !unsupported.contains(&index),
        })
        .collect()
}

fn mastery_option(
    effect: &MasteryEffectView,
    chosen: Option<u32>,
    taken: &[u32],
) -> (Choice, ChoiceRow) {
    let state = if chosen == Some(effect.id) {
        ChoiceState::Chosen
    } else if taken.contains(&effect.id) {
        ChoiceState::Taken
    } else {
        ChoiceState::Free
    };
    let row = ChoiceRow {
        name: None,
        lines: lines(effect.stats.iter().enumerate(), &effect.unsupported_lines),
        state,
    };
    (Choice::Mastery(effect.id), row)
}

/// The option `variant` of `node`, without the lines that every option of the node has.
fn variant_option(
    node: &TreeNodeView,
    variant: &NodeVariantView,
    chosen: Option<u32>,
) -> (Choice, ChoiceRow) {
    let row = ChoiceRow {
        name: (variant.name != node.name).then(|| variant.name.clone()),
        lines: lines(variant.extra_stats(&node.stats), &variant.unsupported_lines),
        state: if chosen == Some(variant.effect_id) {
            ChoiceState::Chosen
        } else {
            ChoiceState::Free
        },
    };
    (Choice::Variant(variant.effect_id), row)
}

/// `path` to node `id` after a change of the build. `None` when it no longer leads to the node.
fn current_path(id: u32, path: ChoicePath, tree: &LoadedTree) -> Option<ChoicePath> {
    let finder = tree.build.finder();
    let set = weapon_set(path.mode);
    if finder.global_block(id, set).is_some() {
        return None;
    }
    if !path.traced {
        let nodes = finder.path_in(id, set)?;
        return Some(ChoicePath { nodes, ..path });
    }
    let allocated = &tree.build.marks.allocated;
    let first = *path.nodes.first()?;
    let connected = finder.path_in(first, set)? == [first]
        && !path.nodes.iter().any(|node| allocated.contains(node));
    connected.then_some(path)
}

impl TreeTab {
    /// Closes the popups that hang on a node. Returns whether one was open.
    pub(crate) fn close_popups(&mut self) -> bool {
        let choice = self.choice_popup.close();
        let socket = self.socket_popover.close();
        choice || socket
    }

    /// Closes the popups that hang on a node and clears the path to it. Returns whether one was
    /// open.
    pub(crate) fn dismiss_popups(&mut self, cx: &mut Context<Self>) -> bool {
        let closed = self.close_popups();
        if closed {
            self.set_hover(None, cx);
        }
        closed
    }

    /// Opens the popup of node `id`, unless no option is free. `path` leads to an unallocated
    /// node.
    pub(crate) fn open_choice(
        &mut self,
        id: u32,
        path: Option<ChoicePath>,
        cx: &mut Context<Self>,
    ) {
        self.choice_popup.close();
        let in_center = self.is_pointer_at_center_copy(id);
        self.choice_popup.target = self.choice_target(id, path, in_center, cx);
        cx.notify();
    }

    /// Follows a change of the build: the options and the path of the open popup can change, and
    /// the popup closes when its node changes hands.
    pub(crate) fn refresh_choice(&mut self, cx: &Context<Self>) {
        self.choice_popup.preview = None;
        let Some(open) = self.choice_popup.target.take() else {
            return;
        };
        let Some(tree) = &self.tree else {
            return;
        };
        if open.generation != self.session.read(cx).build_generation() {
            return;
        }
        let (id, in_center) = (open.node_id, open.in_center);
        let path = match (open.path, tree.build.marks.allocated.contains(&id)) {
            (None, true) => None,
            (Some(path), false) => {
                let Some(path) = current_path(id, path, tree) else {
                    return;
                };
                Some(path)
            }
            _ => return,
        };
        self.choice_popup.target = self.choice_target(id, path, in_center, cx);
    }

    /// Whether the pointer hovers the copy of node `id` in the center of the tree.
    fn is_pointer_at_center_copy(&self, id: u32) -> bool {
        let found = || {
            let build = &self.tree.as_ref()?.build;
            let center = CenterAscendancy::of(&build.graph, &build.marks)?;
            let node = build
                .graph
                .node(id)
                .filter(|_| center.nodes.contains(&id))?;
            let pointer = self.local(self.pointer.hover.as_ref()?.window_position);
            let camera = self.view.camera()?;
            let copy = camera.shifted(center.offset).project(node.position);
            Some(pointer.distance(copy) < pointer.distance(camera.project(node.position)))
        };
        found().unwrap_or(false)
    }

    fn choice_target(
        &self,
        id: u32,
        path: Option<ChoicePath>,
        in_center: bool,
        cx: &Context<Self>,
    ) -> Option<ChoiceTarget> {
        let tree = self.tree.as_ref()?;
        // The variant of an allocated node replaces its name and stats.
        let node = match tree.data.nodes.get(&id) {
            Some(node) => node.clone(),
            None => tree.build.effective_node(&tree.data, id)?.0,
        };
        let (choices, rows): (Vec<Choice>, Vec<ChoiceRow>) = self
            .choice_options(&node, path.is_none(), cx)
            .into_iter()
            .unzip();
        if rows.iter().all(|row| row.state == ChoiceState::Taken) {
            return None;
        }
        let session = self.session.read(cx);
        let manifest = session
            .build_session()
            .assets()
            .game_asset_manifest(tree.data.game)
            .ok()
            .flatten();
        let header = manifest
            .as_deref()
            .and_then(|manifest| HeaderSlices::of(manifest, &node, path.is_none()));
        Some(ChoiceTarget {
            node_id: id,
            name: node.name,
            art: ChoiceArt::new(manifest.as_deref(), header),
            choices,
            rows,
            path,
            in_center,
            generation: session.build_generation(),
        })
    }

    /// The options of `node`, a node without the choice of the build. A build can keep the choice
    /// of a node that is not `allocated`, and the node can still take it.
    fn choice_options(
        &self,
        node: &TreeNodeView,
        allocated: bool,
        cx: &Context<Self>,
    ) -> Vec<(Choice, ChoiceRow)> {
        let Some(tree) = &self.tree else {
            return Vec::new();
        };
        if node.kind == TreeNodeKind::Mastery {
            let effects = self.shown_build(cx).map(|build| &build.mastery_effects);
            let chosen = effects
                .and_then(|effects| effects.get(&node.id))
                .copied()
                .filter(|_| allocated);
            let taken = effects.map_or_default(|all| effects_of_other_masteries(node.id, all));
            return node
                .mastery_effects
                .iter()
                .map(|effect| mastery_option(effect, chosen, &taken))
                .collect();
        }
        match &node.choice {
            Some(NodeChoice::Variant { variants }) => {
                let chosen = tree
                    .build
                    .overrides
                    .get(&node.id)
                    .and_then(|replaced| replaced.variant_effect_id)
                    .filter(|_| allocated);
                variants
                    .iter()
                    .map(|variant| variant_option(node, variant, chosen))
                    .collect()
            }
            Some(NodeChoice::Attribute) => {
                unlocked_attributes(&tree.data.attribute_options, &tree.build.marks.allocated)
                    .map(|option| {
                        let row = ChoiceRow {
                            name: None,
                            lines: lines(option.stats.iter().enumerate(), &[]),
                            state: ChoiceState::Free,
                        };
                        (Choice::Attribute(option.attribute), row)
                    })
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    /// Gives the node of the popup the option at `index` and closes the popup.
    pub(crate) fn pick_choice(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(target) = self.choice_popup.target.take() else {
            return;
        };
        self.choice_popup.close();
        self.set_hover(None, cx);
        cx.notify();
        let free = target
            .rows
            .get(index)
            .is_some_and(|row| row.state == ChoiceState::Free);
        let Some(&choice) = target.choices.get(index).filter(|_| free) else {
            return;
        };
        let node_id = target.node_id;
        let edits = self.edits();
        match (choice, target.path) {
            (Choice::Mastery(effect_id), path) => {
                if let Some(path) = path {
                    edits.allocate(node_id, path.nodes, path.mode, cx);
                }
                edits.set_mastery(node_id, effect_id, cx);
            }
            (Choice::Attribute(attribute), path) => {
                // The menu of an allocated attribute node changes its attribute.
                if let Some(path) = path {
                    self.make_choice(TreeChoice::PathAttribute { attribute }, cx);
                    edits.allocate(node_id, path.nodes, path.mode, cx);
                }
            }
            (Choice::Variant(effect_id), path) => {
                let (path, weapon_set) = path.map_or_default(|path| (path.nodes, path.mode));
                let choice = TreeChoice::NodeVariant {
                    node_id,
                    effect_id,
                    path,
                    weapon_set,
                };
                self.make_choice(choice, cx);
            }
        }
    }

    fn make_choice(&self, choice: TreeChoice, cx: &mut Context<Self>) {
        self.session
            .update(cx, |session, cx| session.make_tree_choice(choice, cx));
    }

    /// Shows the stat changes of the mastery effect at `index` while the pointer is over it.
    fn hover_choice(&mut self, index: usize, hovered: bool, cx: &mut Context<Self>) {
        let Some(target) = &self.choice_popup.target else {
            return;
        };
        let Some(&Choice::Mastery(effect_id)) = target.choices.get(index) else {
            return;
        };
        let shown = self.choice_popup.preview.as_ref().map(|p| p.effect_id);
        if !hovered {
            if shown == Some(effect_id) {
                self.choice_popup.preview = None;
                cx.notify();
            }
            return;
        }
        let free = target.rows[index].state == ChoiceState::Free;
        // The previews are of the active build.
        self.choice_popup.preview = (free && self.role.shows_active()).then(|| EffectPreview {
            effect_id,
            diff: None,
            _task: self.preview_effect(target.node_id, effect_id, cx),
        });
        cx.notify();
    }

    fn preview_effect(&self, node_id: u32, effect_id: u32, cx: &Context<Self>) -> Task<()> {
        let session = self.session.clone();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PREVIEW_DEBOUNCE).await;
            let choice = TreeChoicePreview::Mastery { node_id, effect_id };
            let query = session.read_with(cx, |session, cx| {
                session.query(move |session| session.preview_tree_choice(&choice), cx)
            });
            let Ok(diff) = query.await else {
                return;
            };
            let _ = this.update(cx, |tab, cx| {
                if let Some(preview) = &mut tab.choice_popup.preview {
                    preview.diff = Some(diff);
                    cx.notify();
                }
            });
        })
    }

    /// The open popup, beside its node.
    pub(crate) fn render_choice_popup(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let target = self.choice_popup.target.as_ref()?;
        let tree = self.tree.as_ref()?;
        let node = tree.build.graph.node(target.node_id)?;
        let camera = self.view.camera()?;
        let center = target
            .in_center
            .then(|| CenterAscendancy::of(&tree.build.graph, &tree.build.marks))
            .flatten();
        let bounds = node_bounds(
            self.pointer.origin,
            center.map_or(camera, |center| camera.shifted(center.offset)),
            node,
            &tree.node_radii(),
        );
        let heading = if target.path.is_some() {
            "Allocating this node will give you"
        } else {
            "Reallocating this node will give you"
        };
        let preview = self
            .choice_popup
            .preview
            .as_ref()
            .and_then(|preview| preview.diff.as_ref())
            .and_then(|diff| render_stat_diff_section(heading, &diff.deltas, Theme::get(cx)))
            .map(IntoElement::into_any_element);
        let (picker, closer, hoverer) = (cx.entity(), cx.weak_entity(), cx.weak_entity());
        let popup = ChoicePopup::new(
            "node-choice",
            target.name.clone(),
            target.rows.clone(),
            bounds,
            move |index, window: &mut Window, cx| {
                picker.update(cx, |tab, cx| {
                    window.focus(&tab.focus_handle, cx);
                    tab.pick_choice(index, cx);
                });
            },
            move |_, cx| {
                let _ = closer.update(cx, |tab, cx| {
                    tab.dismiss_popups(cx);
                });
            },
        )
        .art(target.art.clone())
        .on_hover(move |index, hovered, _, cx| {
            let _ = hoverer.update(cx, |tab, cx| tab.hover_choice(index, hovered, cx));
        })
        .aside(preview);
        Some(popup.into_any_element())
    }

    /// Whether the stat changes of an option show.
    #[cfg(test)]
    pub(crate) fn shows_choice_preview(&self) -> bool {
        let preview = self.choice_popup.preview.as_ref();
        preview.is_some_and(|preview| preview.diff.is_some())
    }

    /// The labels of the options in the open popup.
    #[cfg(test)]
    pub(crate) fn choice_rows(&self) -> Vec<(String, ChoiceState)> {
        self.choice_popup.target.as_ref().map_or_default(|target| {
            target
                .rows
                .iter()
                .map(|row| (row.label(), row.state))
                .collect()
        })
    }
}
