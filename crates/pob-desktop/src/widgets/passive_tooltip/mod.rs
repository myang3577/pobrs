//! The tooltip of a passive node in the in-game frame: header art, stats, masteries, stat diffs,
//! gold refund cost, jewel sockets, granted skills, and balanced multi-column layout.

mod body;
pub(crate) mod choice_popup;
pub mod columns;
mod diffs;
#[cfg(test)]
mod keywords_tests;
mod notices;
mod socket;

use std::sync::Arc;

use gpui::{
    App, Div, FontWeight, ImageSource, InteractiveElement, IntoElement, ObjectFit, ParentElement,
    RenderOnce, SharedString, Styled, StyledImage, Window, div, img, prelude::FluentBuilder, px,
    rgb, rgba,
};
use pob_build::NodeDiffPreview;
use pob_core::tree_annotations::{ThresholdAttribute, TimelessNodeAnnotation};
use pob_data_gen::assets::GameAssetManifest;
use pob_session::views::tree::nodes::{MasteryEffectView, TreeNodeKind, TreeNodeView};
use pob_tree_model::path::GlobalNodeBlock;
use rubigo::Theme;

use self::body::build_body_blocks;
pub use self::body::timeless_node;
use self::columns::split_into_columns;
pub use self::diffs::{diff_sections, gold_refund};
use self::notices::WeaponSetWarning;
pub use self::socket::JewelCardData;
use self::socket::{
    render_allocated_socket, render_compare_only_socket, render_compared_unallocated_socket,
};
use crate::assets::asset_path;
use crate::widgets::colors;
use crate::widgets::gem_tooltip::{GemTooltipState, granted_skills_panel};

/// The height of the header art, in pixels.
const HEADER_HEIGHT: f32 = 38.0;

/// The three slices of a header: the left cap, the stretched middle, and the right cap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeaderSlices {
    left: SharedString,
    middle: SharedString,
    right: SharedString,
}

impl HeaderSlices {
    /// The header art of `node` in `manifest`: the first art set of its kind that the manifest
    /// has. `None` when the manifest has none.
    #[must_use]
    pub fn of(
        manifest: &GameAssetManifest,
        node: &TreeNodeView,
        allocated_mastery: bool,
    ) -> Option<Self> {
        let slice = |prefix: &str, part: &str| {
            let path = manifest.ui_icons.get(&format!("{prefix}{part}"))?;
            Some(SharedString::from(asset_path(manifest.game, path)))
        };
        header_prefixes(node, allocated_mastery)
            .iter()
            .find_map(|prefix| {
                Some(Self {
                    left: slice(prefix, "left")?,
                    middle: slice(prefix, "middle")?,
                    right: slice(prefix, "right")?,
                })
            })
    }
}

/// The header art names for `node`, best first, as upstream `PassiveTreeView:AddNodeName`.
fn header_prefixes(node: &TreeNodeView, allocated_mastery: bool) -> &'static [&'static str] {
    let ascendancy = node.ascendancy || node.ascendancy_name.is_some();
    let oracle = node.unlock_ascendancy.is_some();
    match node.kind {
        TreeNodeKind::Mastery if allocated_mastery => &[
            "masteryheaderallocated",
            "masteryheaderunallocated",
            "notablepassiveheader",
        ],
        TreeNodeKind::Mastery => &["masteryheaderunallocated", "notablepassiveheader"],
        _ if ascendancy => &["ascendancypassiveheader", "notablepassiveheader"],
        TreeNodeKind::Keystone if oracle => {
            &["oraclekeystonepassiveheader", "keystonepassiveheader"]
        }
        TreeNodeKind::Normal if oracle => &["oraclenormalpassiveheader", "normalpassiveheader"],
        TreeNodeKind::Notable if oracle => &["oraclenotablepassiveheader", "notablepassiveheader"],
        TreeNodeKind::Keystone => &["keystonepassiveheader"],
        TreeNodeKind::Notable => &["notablepassiveheader"],
        TreeNodeKind::Socket => &["jewelpassiveheader"],
        TreeNodeKind::Normal | TreeNodeKind::Start => &["normalpassiveheader"],
    }
}

const fn kind_label(kind: TreeNodeKind) -> &'static str {
    match kind {
        TreeNodeKind::Normal => "normal",
        TreeNodeKind::Notable => "notable",
        TreeNodeKind::Keystone => "keystone",
        TreeNodeKind::Mastery => "mastery",
        TreeNodeKind::Socket => "socket",
        TreeNodeKind::Start => "start",
    }
}

/// An oil or Distilled Emotion of an anoint recipe.
#[derive(Clone)]
pub struct RecipeIngredient {
    /// The short name, such as `Clear` for Clear Oil.
    pub name: String,
    /// The icon.
    pub icon: Option<ImageSource>,
}

/// The ingredients of an anoint recipe with their icons, joined by `•`.
#[must_use]
pub fn recipe_line(recipe: &[RecipeIngredient], theme: &Theme) -> Div {
    let mut line = div()
        .flex()
        .items_center()
        .text_size(px(14.))
        .text_color(theme.colors.accent);
    for (index, ingredient) in recipe.iter().enumerate() {
        if index > 0 {
            line = line.child(div().px(px(3.)).child("•"));
        }
        if let Some(icon) = &ingredient.icon {
            line = line.child(
                img(icon.clone())
                    .size(px(16.))
                    .object_fit(ObjectFit::Contain)
                    .mr(px(2.8)),
            );
        }
        line = line.child(ingredient.name.clone());
    }
    line
}

/// Whether a hovered node is an allocated socket and whether its jewel can be edited.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SocketTooltipMode {
    /// Regular node or unallocated socket.
    #[default]
    Standard,
    /// Allocated socket whose jewel card should be shown.
    Allocated {
        /// Whether right-clicking opens the jewel picker.
        can_edit: bool,
    },
}

/// Whether `PoE` 2 node notes are supported on this tooltip and any existing note text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum NodeNoteState {
    /// `PoE` 1 or context without node notes.
    #[default]
    Unsupported,
    /// `PoE` 2 node note, optionally populated.
    Supported(Option<String>),
}

/// Compared-build jewel state for a socket tooltip.
#[derive(Debug, Clone, Default)]
pub enum ComparedSocketState {
    /// Not comparing a build.
    #[default]
    None,
    /// Compared build has an empty socket here.
    Empty,
    /// Compared build sockets this jewel here.
    Jewel(Box<JewelCardData>),
}

/// Where the card of a passive shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CardPlace {
    /// Beside the pointer, with the tips for a tooltip.
    Tooltip,
    /// On a page, where the tips do not apply.
    Page,
}

/// The tooltip of a hovered passive node.
#[derive(Clone, IntoElement)]
#[must_use]
pub struct PassiveTooltip {
    pub(super) node: TreeNodeView,
    pub(super) place: CardPlace,
    pub(super) replaced: bool,
    pub(super) compare_only: bool,
    header: Option<HeaderSlices>,
    pub(super) manifest: Option<Arc<GameAssetManifest>>,
    recipe: Vec<RecipeIngredient>,
    pub(super) mastery_effect: Option<MasteryEffectView>,
    pub(super) compared_mastery_effect: Option<MasteryEffectView>,
    pub(super) taken_mastery_effect_ids: Vec<u32>,
    timeless: Option<TimelessNodeAnnotation>,
    pub(super) threshold_attributes: Vec<ThresholdAttribute>,
    pub(super) start_distance: u32,
    pub(super) path_length: usize,
    pub(super) without_path: bool,
    pub(super) traced_nodes: Option<usize>,
    pub(super) preview: Option<NodeDiffPreview>,
    pub(super) alone: Option<NodeDiffPreview>,
    pub(super) gold_per_node: u32,
    pub(super) global_block: Option<GlobalNodeBlock>,
    only_weapon_set_warning: WeaponSetWarning,
    pub(super) missing_unlock_nodes: Vec<String>,
    pub(super) note: NodeNoteState,
    pub(super) socket_mode: SocketTooltipMode,
    pub(super) socketed_jewel: Option<JewelCardData>,
    /// `[Str, Dex, Int]` that the socketed jewel counts in its radius.
    pub(super) radius_attributes: Option<[Option<f64>; 3]>,
    pub(super) compared_socket: ComparedSocketState,
    granted_skills: Vec<(String, GemTooltipState)>,
    max_height: Option<f32>,
}

impl PassiveTooltip {
    /// The tooltip of `node`.
    pub const fn new(node: TreeNodeView) -> Self {
        Self {
            node,
            place: CardPlace::Tooltip,
            replaced: false,
            compare_only: false,
            header: None,
            manifest: None,
            recipe: Vec::new(),
            mastery_effect: None,
            compared_mastery_effect: None,
            taken_mastery_effect_ids: Vec::new(),
            timeless: None,
            threshold_attributes: Vec::new(),
            start_distance: 0,
            path_length: 0,
            without_path: false,
            traced_nodes: None,
            preview: None,
            alone: None,
            gold_per_node: 0,
            global_block: None,
            only_weapon_set_warning: WeaponSetWarning::None,
            missing_unlock_nodes: Vec::new(),
            note: NodeNoteState::Unsupported,
            socket_mode: SocketTooltipMode::Standard,
            socketed_jewel: None,
            radius_attributes: None,
            compared_socket: ComparedSocketState::None,
            granted_skills: Vec::new(),
            max_height: None,
        }
    }

    /// The id of the node.
    pub(crate) const fn node_id(&self) -> u32 {
        self.node.id
    }

    /// Shows the card on a page, without the tips for a tooltip.
    pub const fn on_page(mut self) -> Self {
        self.place = CardPlace::Page;
        self
    }

    /// Marks the node as replaced by a tattoo, runegraft, attribute, or variant override.
    pub const fn replaced(mut self, replaced: bool) -> Self {
        self.replaced = replaced;
        self
    }

    /// Marks the node as existing only in the compared build
    /// (`PassiveTreeView:AddCompareNodeTooltip`).
    pub const fn compare_only(mut self, compare_only: bool) -> Self {
        self.compare_only = compare_only;
        self
    }

    /// Draws the header in the in-game art.
    pub fn header(mut self, header: Option<HeaderSlices>) -> Self {
        self.header = header;
        self
    }

    /// Supplies the asset manifest for nested item card header art.
    pub fn manifest(mut self, manifest: Option<Arc<GameAssetManifest>>) -> Self {
        self.manifest = manifest;
        self
    }

    /// The ingredients of the anoint recipe of the node.
    pub fn recipe(mut self, recipe: Vec<RecipeIngredient>) -> Self {
        self.recipe = recipe;
        self
    }

    /// The effect that the build chose for the mastery.
    pub fn mastery_effect(mut self, effect: Option<MasteryEffectView>) -> Self {
        self.mastery_effect = effect;
        self
    }

    /// The mastery effect allocated by a compared tree spec when it differs.
    pub fn compared_mastery_effect(mut self, effect: Option<MasteryEffectView>) -> Self {
        self.compared_mastery_effect = effect;
        self
    }

    /// Mastery effect IDs already allocated on other masteries.
    pub fn taken_mastery_effect_ids(mut self, ids: Vec<u32>) -> Self {
        self.taken_mastery_effect_ids = ids;
        self
    }

    /// Timeless jewel annotation transforming the node name and stats.
    pub fn timeless(mut self, timeless: Option<TimelessNodeAnnotation>) -> Self {
        self.timeless = timeless;
        self
    }

    /// Threshold jewel attributes supported by this socket.
    pub fn threshold_attributes(mut self, attrs: Vec<ThresholdAttribute>) -> Self {
        self.threshold_attributes = attrs;
        self
    }

    /// Distance from an allocated `PoE` 1 jewel socket to the class start.
    pub const fn start_distance(mut self, distance: u32) -> Self {
        self.start_distance = distance;
        self
    }

    /// The number of points that the path to the node costs.
    pub const fn path_length(mut self, length: usize) -> Self {
        self.path_length = length;
        self
    }

    /// Whether a jewel lets the build allocate the node without a path to it.
    pub const fn without_path(mut self, without_path: bool) -> Self {
        self.without_path = without_path;
        self
    }

    /// Length of the active Shift trace when this node is part of it.
    pub const fn traced_nodes(mut self, count: Option<usize>) -> Self {
        self.traced_nodes = count;
        self
    }

    /// Stat diff preview for clicking the node (or allocating its path).
    pub fn preview(mut self, preview: Option<NodeDiffPreview>) -> Self {
        self.preview = preview;
        self
    }

    /// Stat diff preview for toggling only this node.
    pub fn alone(mut self, alone: Option<NodeDiffPreview>) -> Self {
        self.alone = alone;
        self
    }

    /// Gold refund cost of the node at the build's character level.
    pub const fn gold_per_node(mut self, gold: u32) -> Self {
        self.gold_per_node = gold;
        self
    }

    /// `PoE` 2 global-node weapon-set warning.
    pub fn global_block(mut self, block: Option<GlobalNodeBlock>) -> Self {
        self.global_block = block;
        self
    }

    /// Warns that an `isOnlyWeaponSet` node cannot be allocated outside weapon-set mode.
    pub const fn only_weapon_set_warning(mut self, warn: bool) -> Self {
        self.only_weapon_set_warning = if warn {
            WeaponSetWarning::OutsideWeaponSet
        } else {
            WeaponSetWarning::None
        };
        self
    }

    /// Names of required `PoE` 2 unlock nodes that are not currently allocated.
    pub fn missing_unlock_nodes(mut self, nodes: Vec<String>) -> Self {
        self.missing_unlock_nodes = nodes;
        self
    }

    /// `PoE` 2 node note state.
    pub fn note(mut self, note: NodeNoteState) -> Self {
        self.note = note;
        self
    }

    /// Marks this hovered node as an allocated jewel socket.
    pub const fn allocated_socket(mut self, allocated: bool, can_edit: bool) -> Self {
        self.socket_mode = if allocated {
            SocketTooltipMode::Allocated { can_edit }
        } else {
            SocketTooltipMode::Standard
        };
        self
    }

    /// Jewel currently socketed in this socket.
    pub fn socketed_jewel(mut self, jewel: Option<JewelCardData>) -> Self {
        self.socketed_jewel = jewel;
        self
    }

    /// The `[Str, Dex, Int]` that the socketed jewel counts in its radius.
    pub const fn radius_attributes(mut self, values: Option<[Option<f64>; 3]>) -> Self {
        self.radius_attributes = values;
        self
    }

    /// Jewel in this socket in a compared build, when comparing.
    pub fn compared_socket(mut self, jewel: ComparedSocketState) -> Self {
        self.compared_socket = jewel;
        self
    }

    /// Skill gem tooltips granted by this passive node.
    pub fn granted_skills(mut self, skills: Vec<(String, GemTooltipState)>) -> Self {
        self.granted_skills = skills;
        self
    }

    /// Maximum tooltip height in stage pixels, enabling balanced multi-column layout when needed.
    pub const fn max_height(mut self, max_height: Option<f32>) -> Self {
        self.max_height = max_height;
        self
    }

    pub(super) fn render_header(&self, node: &TreeNodeView, theme: &Theme) -> Div {
        let title = div()
            .flex()
            .flex_col()
            .items_center()
            .relative()
            .child(div().font_weight(FontWeight::BOLD).child(node.name.clone()))
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(rgba(0xebe0_c8c7))
                    .child(kind_label(node.kind)),
            )
            .when(!self.recipe.is_empty(), |el| {
                el.child(self.render_recipe(theme))
            });
        header_frame(self.header.as_ref(), title, theme)
    }

    fn render_recipe(&self, theme: &Theme) -> Div {
        recipe_line(&self.recipe, theme)
    }

    fn render_granted_skills(&self, theme: &Theme) -> Option<Div> {
        granted_skills_panel(&self.granted_skills, theme)
    }
}

/// `title` in the header art `art` of a passive node.
fn header_frame(art: Option<&HeaderSlices>, title: Div, theme: &Theme) -> Div {
    let Some(art) = art else {
        return div().px(px(7.7)).py(px(4.9)).child(title);
    };
    let cap = |path: &SharedString| img(path.clone()).absolute().top_0().h_full();
    div()
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .min_h(px(HEADER_HEIGHT))
        .px(px(28.))
        .py(px(3.5))
        .overflow_hidden()
        .child(
            img(art.middle.clone())
                .absolute()
                .inset_0()
                .size_full()
                .object_fit(ObjectFit::Fill),
        )
        .child(cap(&art.left).left_0())
        .child(cap(&art.right).right_0())
        .child(title)
        .text_color(theme.colors.accent)
}

/// The frame of the tooltip of a passive node.
pub(super) fn tooltip_frame(theme: &Theme) -> Div {
    div()
        .max_w(px(800.))
        .bg(rgb(0x0014_1416))
        .border_1()
        .border_color(theme.colors.accent)
        .text_size(theme.text.size)
        .line_height(gpui::relative(1.25))
        .text_color(theme.colors.text)
}

impl RenderOnce for PassiveTooltip {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::get(cx);
        let main_card = if self.compare_only
            && self.node.kind == TreeNodeKind::Socket
            && let Some(card) = render_compare_only_socket(&self, theme)
        {
            card
        } else if let SocketTooltipMode::Allocated { can_edit } = self.socket_mode {
            render_allocated_socket(&self, can_edit, theme)
        } else if self.node.kind == TreeNodeKind::Socket
            && let Some(card) = render_compared_unallocated_socket(&self, theme)
        {
            card
        } else {
            let node = timeless_node(&self.node, self.timeless.as_ref());
            let blocks = build_body_blocks(&self, &node, theme);
            let cols = split_into_columns(blocks, self.max_height);
            let body = if cols.len() > 1 {
                let mut row = div()
                    .flex()
                    .items_start()
                    .px(px(7.7))
                    .py(px(4.9))
                    .gap(px(16.));
                for (ix, col) in cols.into_iter().enumerate() {
                    row = row.child(
                        div()
                            .w(px(300.))
                            .when(ix > 0, |el| {
                                el.pl(px(12.)).border_l_1().border_color(colors::border())
                            })
                            .children(col),
                    );
                }
                row
            } else {
                div()
                    .px(px(7.7))
                    .py(px(4.9))
                    .children(cols.into_iter().next().unwrap_or_default())
            };
            tooltip_frame(theme)
                .child(self.render_header(&node, theme))
                .child(body)
        };

        let node_id = self.node.id;
        let skills = self.render_granted_skills(theme);
        let card = if let Some(skills) = skills {
            div()
                .flex()
                .items_start()
                .gap(px(5.))
                .child(main_card)
                .child(skills)
        } else {
            main_card
        };
        card.debug_selector(move || format!("passive-tooltip-{node_id}"))
    }
}
