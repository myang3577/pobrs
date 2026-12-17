//! The tooltip of a passive node in the in-game frame: the header art of the node kind, the
//! name, the stats, the reminder and flavour text, and the length of the path to the node.

use gpui::{
    AnyElement, Div, FontWeight, Hsla, ImageSource, IntoElement, ObjectFit, ParentElement,
    RenderOnce, SharedString, Styled, StyledImage, Window, div, img, prelude::FluentBuilder, px,
    rgb, rgba,
};
use pob_data_gen::assets::GameAssetManifest;
use pob_workbench::views::tree::nodes::{MasteryEffectView, TreeNodeKind, TreeNodeView};
use rubigo::Theme;

use crate::assets::asset_path;
use crate::widgets::colors;

/// The height of the header art, in pixels.
const HEADER_HEIGHT: f32 = 38.0;
const TRACE_TIP: &str = "Tip: To reach this node by a different path, hold Shift, then trace the path and click this node";

/// The three slices of a header: the left cap, the stretched middle, and the right cap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeaderArt {
    left: SharedString,
    middle: SharedString,
    right: SharedString,
}

impl HeaderArt {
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

/// The tooltip of a hovered passive node.
#[derive(IntoElement)]
#[must_use]
pub struct PassiveTooltip {
    node: TreeNodeView,
    header: Option<HeaderArt>,
    recipe: Vec<RecipeIngredient>,
    mastery_effect: Option<MasteryEffectView>,
    path_length: usize,
}

impl PassiveTooltip {
    /// The tooltip of `node`.
    pub const fn new(node: TreeNodeView) -> Self {
        Self {
            node,
            header: None,
            recipe: Vec::new(),
            mastery_effect: None,
            path_length: 0,
        }
    }

    /// Draws the header in the in-game art.
    pub fn header(mut self, header: Option<HeaderArt>) -> Self {
        self.header = header;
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

    /// The number of points that the path to the node costs.
    pub const fn path_length(mut self, length: usize) -> Self {
        self.path_length = length;
        self
    }
}

/// A section under a hairline, as the sections of the tooltip body.
fn section(theme: &Theme) -> Div {
    div()
        .mt(px(3.5))
        .pt(px(3.5))
        .border_t_1()
        .border_color(colors::border())
        .line_height(gpui::relative(1.25))
        .text_size(theme.text.small)
}

fn lines(lines: &[String], unsupported: &[usize], prefix: &str) -> Vec<AnyElement> {
    lines
        .iter()
        .enumerate()
        .map(|(index, line)| {
            div()
                .when(unsupported.contains(&index), |el| {
                    el.text_color(colors::danger())
                })
                .child(format!("{prefix}{line}"))
                .into_any_element()
        })
        .collect()
}

impl PassiveTooltip {
    fn render_header(&self, theme: &Theme) -> Div {
        let title = div()
            .flex()
            .flex_col()
            .items_center()
            .relative()
            .child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .child(self.node.name.clone()),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(rgba(0xebe0_c8c7))
                    .child(kind_label(self.node.kind)),
            )
            .when(!self.recipe.is_empty(), |el| {
                el.child(self.render_recipe(theme))
            });
        let Some(art) = &self.header else {
            return div().px(px(7.7)).py(px(4.9)).child(title);
        };
        let cap = |path: &SharedString| img(path.clone()).absolute().top_0().h_full();
        div()
            .relative()
            .flex()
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

    fn render_recipe(&self, theme: &Theme) -> Div {
        let mut line = div()
            .flex()
            .items_center()
            .text_size(px(12.8))
            .text_color(theme.colors.accent);
        for (index, ingredient) in self.recipe.iter().enumerate() {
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

    fn render_stats(&self, theme: &Theme) -> Vec<AnyElement> {
        let node = &self.node;
        if node.kind != TreeNodeKind::Mastery {
            return lines(&node.stats, &node.unsupported_lines, "");
        }
        if let Some(effect) = &self.mastery_effect {
            return lines(&effect.stats, &effect.unsupported_lines, "");
        }
        if node.mastery_effects.is_empty() {
            return lines(&node.stats, &node.unsupported_lines, "");
        }
        let mut out = vec![
            div()
                .text_color(theme.colors.text_muted)
                .child("Available Mastery node options are:")
                .into_any_element(),
        ];
        for effect in &node.mastery_effects {
            out.push(
                div()
                    .mt(px(2.))
                    .children(lines(&effect.stats, &effect.unsupported_lines, ""))
                    .into_any_element(),
            );
        }
        out
    }

    fn text_section(theme: &Theme, text: &[String], color: Hsla) -> Option<Div> {
        (!text.is_empty()).then(|| {
            section(theme)
                .text_color(color)
                .italic()
                .children(text.iter().map(|line| div().child(line.clone())))
        })
    }

    fn render_path(&self, theme: &Theme) -> Option<Div> {
        (self.path_length > 0).then(|| {
            div()
                .mt(px(3.5))
                .text_color(rgb(0x4f_d8_eb))
                .text_size(px(11.9))
                .child(format!("{} points to node", self.path_length))
                .when(self.path_length > 1, |el| {
                    el.child(
                        section(theme)
                            .text_color(theme.colors.text_muted)
                            .text_size(px(10.9))
                            .child(TRACE_TIP),
                    )
                })
        })
    }
}

impl RenderOnce for PassiveTooltip {
    fn render(self, _: &mut Window, cx: &mut gpui::App) -> impl IntoElement {
        let theme = Theme::get(cx);
        let flavour_color = rgb(0xaf_60_25).into();
        let reminder_color = rgb(0xa0_a0_80).into();
        let body = div()
            .px(px(7.7))
            .py(px(4.9))
            .children(self.render_stats(theme))
            .children(Self::text_section(
                theme,
                &self.node.reminder_text,
                reminder_color,
            ))
            .children(Self::text_section(
                theme,
                &self.node.flavour_text,
                flavour_color,
            ))
            .children(self.render_path(theme));
        div()
            .max_w(px(800.))
            .bg(rgb(0x0014_1416))
            .border_1()
            .border_color(theme.colors.accent)
            .text_size(theme.text.size)
            .line_height(gpui::relative(1.25))
            .text_color(theme.colors.text)
            .child(self.render_header(theme))
            .child(body)
    }
}
