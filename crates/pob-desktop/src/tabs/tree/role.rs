//! What a passive tree canvas shows and edits: the Tree tab, or one of the trees of the Compare
//! tab (`CompareTab.lua`).

use gpui::{App, Context, Entity, Window};
use pob_session::BuildView;
use pob_session::edit::sets::compare::ComparedEdit;
use pob_session::edit::tree_choices::TreeChoice;
use pob_session::views::compare::compare_tree_diff;
use pob_session::views::tree::cluster::ClusterGraphView;
use pob_session::views::tree::nodes::{TreeNodeKind, TreeNodeView};
use pob_tree_model::overlay::SpecCompare;
use pob_tree_model::path::NodeClick;
use rustc_hash::FxHashMap;

use super::TreeTab;
use super::interaction::diff::PreviewBuild;
use super::toolbar::spec_compare::{enrich_compare_only, spec_compare_overlay};
use crate::session::SessionController;
use crate::tabs::compare::ComparedBuilds;
use crate::widgets::passive_tooltip::ComparedSocketState;

/// The build of a tree and the tools that it has.
pub(crate) enum TreeRole {
    /// The Tree tab: the active build with every tool.
    Tab,
    /// The Compare tab: the active build with the search only. With `overlay`, the tree marks the
    /// differences and the jewels of the compared build.
    Compare {
        /// The compared builds.
        compared: Entity<ComparedBuilds>,
        /// Whether the tree shows the compared build over the active build.
        overlay: bool,
    },
    /// The Compare tab: the shown compared build, which the clicks edit. It has the search and
    /// the stat previews of that build only, and no node choices, saved view, or jewel picking.
    Compared(Entity<ComparedBuilds>),
}

impl TreeRole {
    /// Whether the tree is the Tree tab, with its toolbar and drawers.
    pub(crate) const fn is_tab(&self) -> bool {
        matches!(self, Self::Tab)
    }

    /// The compared builds that the tree shows and edits, when it shows a compared build.
    pub(crate) const fn compared_build(&self) -> Option<&Entity<ComparedBuilds>> {
        match self {
            Self::Compared(compared) => Some(compared),
            Self::Tab | Self::Compare { .. } => None,
        }
    }

    /// Whether the tree shows the active build, so that its camera, search, and node choices
    /// belong to that build.
    pub(crate) const fn shows_active(&self) -> bool {
        !matches!(self, Self::Compared(_))
    }

    /// The build whose stat changes the node tooltips show. `None` while the compared builds
    /// load.
    pub(crate) fn preview_build(&self, cx: &App) -> Option<PreviewBuild> {
        match self {
            Self::Tab | Self::Compare { .. } => Some(PreviewBuild::Active),
            Self::Compared(compared) => compared.read(cx).active().map(PreviewBuild::Compared),
        }
    }

    /// The compared builds whose differences the tree marks over the active build.
    fn overlay_of(&self) -> Option<&Entity<ComparedBuilds>> {
        match self {
            Self::Compare {
                compared,
                overlay: true,
            } => Some(compared),
            Self::Tab | Self::Compare { .. } | Self::Compared(_) => None,
        }
    }
}

/// The marks of the differences of the compared build, its cluster subgraph, and its mastery
/// effects by node.
pub(crate) struct ComparedMarks {
    spec: SpecCompare,
    cluster: ClusterGraphView,
    masteries: FxHashMap<u32, u32>,
}

/// Where the edits of a tree go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TreeEdits {
    /// The active build.
    Active(Entity<SessionController>),
    /// The shown compared build.
    Compared(Entity<ComparedBuilds>),
}

impl TreeEdits {
    /// Allocates `node_id` through `path` in allocation mode `mode`, as the confirm of a node
    /// choice does: a path of one node toggles the node.
    pub(crate) fn allocate(&self, node_id: u32, path: Vec<u32>, mode: u32, cx: &mut App) {
        let click = if path.len() >= 2 {
            NodeClick::AllocatePath(path)
        } else {
            NodeClick::Toggle(node_id)
        };
        self.node_click(click, mode, cx);
    }

    /// Selects the effect `effect_id` of the mastery `node_id`.
    pub(crate) fn set_mastery(&self, node_id: u32, effect_id: u32, cx: &mut App) {
        match self {
            Self::Active(session) => session.update(cx, |session, cx| {
                session.make_tree_choice(
                    TreeChoice::Mastery {
                        node_id,
                        effect_id: Some(effect_id),
                    },
                    cx,
                );
            }),
            Self::Compared(compared) => compared.update(cx, |compared, cx| {
                let edit = ComparedEdit::SetMasteryEffect {
                    node_id,
                    effect_id: Some(effect_id),
                };
                compared.edit(edit, cx);
            }),
        }
    }

    /// Allocates or unallocates the nodes of `click` in allocation mode `mode`.
    pub(crate) fn node_click(&self, click: NodeClick, mode: u32, cx: &mut App) {
        match self {
            Self::Active(session) => session.update(cx, |session, cx| match click {
                NodeClick::Toggle(id) => {
                    session.run_edit(move |session| session.toggle_passive_node(id, mode), cx);
                }
                NodeClick::AllocatePath(path) => {
                    session.run_edit(
                        move |session| session.allocate_passive_nodes(&path, mode),
                        cx,
                    );
                }
            }),
            Self::Compared(compared) => {
                let edit = match click {
                    NodeClick::Toggle(node_id) => ComparedEdit::ToggleNode {
                        node_id,
                        weapon_set: mode,
                    },
                    NodeClick::AllocatePath(node_ids) => ComparedEdit::AllocateNodes {
                        node_ids,
                        weapon_set: mode,
                    },
                };
                compared.update(cx, |compared, cx| compared.edit(edit, cx));
            }
        }
    }
}

impl TreeTab {
    /// The tree of the active build in the Compare tab, which can show `compared` over it.
    pub(crate) fn compare(
        session: Entity<SessionController>,
        compared: Entity<ComparedBuilds>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let role = TreeRole::Compare {
            compared,
            overlay: true,
        };
        Self::with_role(session, role, window, cx)
    }

    /// The tree of the shown build of `compared` in the Compare tab.
    pub(crate) fn compared(
        session: Entity<SessionController>,
        compared: Entity<ComparedBuilds>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::with_role(session, TreeRole::Compared(compared), window, cx)
    }

    /// Keeps the search text in the shown build, when the tree shows the active build.
    pub(crate) fn save_search(&mut self, query: String, cx: &mut Context<Self>) {
        if self.role.shows_active() {
            self.saved_view
                .schedule_search(self.session.clone(), query, cx);
        }
    }

    /// The build that the tree shows.
    pub(crate) fn shown_build<'a>(&self, cx: &'a App) -> Option<&'a BuildView> {
        match self.role.compared_build() {
            Some(compared) => compared.read(cx).compared(),
            None => self.session.read(cx).build(),
        }
    }

    /// The revision of the shown build, which changes with each edit of it.
    pub(crate) fn shown_revision(&self, cx: &App) -> u64 {
        match self.role.compared_build() {
            Some(compared) => compared.read(cx).revision(),
            None => self.session.read(cx).build_revision(),
        }
    }

    /// Where the edits of the tree go.
    pub(crate) fn edits(&self) -> TreeEdits {
        self.role.compared_build().map_or_else(
            || TreeEdits::Active(self.session.clone()),
            |compared| TreeEdits::Compared(compared.clone()),
        )
    }

    /// Sets whether the active tree of the Compare tab shows the compared build over it.
    pub(crate) fn set_compare_overlay(&mut self, shown: bool, cx: &mut Context<Self>) {
        if let TreeRole::Compare { overlay, .. } = &mut self.role
            && *overlay != shown
        {
            *overlay = shown;
            self.sync_compared_marks(cx);
            cx.notify();
        }
    }

    /// Takes the differences of the compared build again, after a change of it.
    pub(crate) fn sync_compared_marks(&mut self, cx: &mut Context<Self>) {
        self.compared_marks = self.role.overlay_of().and_then(|compared| {
            let read = compared.read(cx);
            let diff = read.diff()?;
            let cluster = read.compared().map_or_default(|b| b.cluster_graph.clone());
            let tree = self.tree.as_ref()?;
            let is_mastery = |id| {
                tree.data
                    .nodes
                    .get(&id)
                    .is_some_and(|node| node.kind == TreeNodeKind::Mastery)
            };
            let shown = compare_tree_diff(&diff.tree, tree.data.game, is_mastery);
            let (spec, masteries) = spec_compare_overlay(&shown);
            Some(ComparedMarks {
                spec,
                cluster,
                masteries,
            })
        });
        self.refresh_overlay_marks();
    }

    /// The marks of the compared tree spec or of the compared build, enriched with compare-only
    /// cluster subgraph nodes and their tooltip views.
    pub(crate) fn spec_compare_overlay_and_views(
        &self,
    ) -> (Option<SpecCompare>, FxHashMap<u32, TreeNodeView>) {
        let (mut overlay, cluster) = if self.role.is_tab() {
            let Some(overlay) = self.compare.overlay().cloned() else {
                return (None, FxHashMap::default());
            };
            (overlay, self.compare.compared_cluster())
        } else {
            let Some(marks) = self.compared_marks.as_ref() else {
                return (None, FxHashMap::default());
            };
            (marks.spec.clone(), &marks.cluster)
        };
        let views = self.tree.as_ref().map_or_else(FxHashMap::default, |tree| {
            enrich_compare_only(
                &mut overlay,
                cluster,
                &tree.build.graph,
                &tree.build.marks.allocated,
            )
        });
        (Some(overlay), views)
    }

    /// The mastery effect that the compared spec or the compared build has on `node_id`.
    pub(crate) fn compared_mastery(&self, node_id: u32) -> Option<u32> {
        if self.role.is_tab() {
            return self.compare.compared_mastery(node_id);
        }
        self.compared_marks
            .as_ref()
            .and_then(|marks| marks.masteries.get(&node_id).copied())
    }

    /// The jewel that the compared build has in the socket `node_id`, when the tree shows it over
    /// the active build (`addCompareJewelSection` of upstream `PassiveTreeView.lua`).
    pub(crate) fn compared_socket(&self, node_id: u32, cx: &App) -> ComparedSocketState {
        let Some(build) = self
            .role
            .overlay_of()
            .and_then(|compared| compared.read(cx).compared())
        else {
            return ComparedSocketState::None;
        };
        let Some(socket) = build.jewel_sockets.iter().find(|s| s.node_id == node_id) else {
            return ComparedSocketState::None;
        };
        let jewel = socket
            .item_id
            .and_then(|id| build.jewel_items.iter().find(|item| item.id == id));
        jewel.map_or(ComparedSocketState::Empty, |item| {
            let card = build.item_cards.get(&item.id).cloned();
            ComparedSocketState::Jewel(Box::new((item.clone(), card)))
        })
    }
}
