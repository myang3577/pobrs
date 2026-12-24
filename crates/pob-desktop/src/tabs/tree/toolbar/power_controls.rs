//! The controls of the node power in the panel: the stat, the search depth, and the heat map.

use gpui::{App, Context, IntoElement, ParentElement, Styled, div, prelude::*, px};
use pob_build::PowerMetric;
use rubigo::{Button, Checkbox, TextTooltip, Theme};

use super::float::segments;
use super::power::{NodePowerState, PowerDepth, STAT_PICKS};

/// What the heat map shows.
const HEATMAP_HELP: &str = "Colors each passive by its gain for the stat.\n\
Brighter passives are stronger. Passives without a gain are black.\n\
Offense shows as orange, and defense or a single stat as blue.";

const DEPTH_HELP: &str = "The number of points that a passive can be away from your tree.\n\
A lower number is faster.";

/// What a control of the node power does in its view.
pub(crate) struct PowerControls<V: 'static> {
    pub(crate) on_metric: fn(&mut V, PowerMetric, &mut Context<V>),
    pub(crate) on_heatmap: fn(&mut V, bool, &mut Context<V>),
}

impl NodePowerState {
    /// The stat, the search depth with `options` after it, and the heat map check box.
    pub(crate) fn render_controls<V: 'static>(
        &self,
        actions: &PowerControls<V>,
        options: impl IntoElement,
        cx: &Context<V>,
    ) -> impl IntoElement {
        let on_heatmap = actions.on_heatmap;
        let view = cx.entity().downgrade();
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(8.))
            .child(self.render_stat_picks(actions.on_metric, cx))
            .child(self.stat_select.clone())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(self.render_depth(cx).flex_1())
                    .child(options),
            )
            .child(
                div()
                    .id("node-power-toggle-wrap")
                    .tooltip(|_, cx| cx.new(|_| TextTooltip(HEATMAP_HELP.into())).into())
                    .child(
                        Checkbox::new(
                            "node-power-toggle",
                            "Show the gains on the tree",
                            self.heatmap_shown(),
                        )
                        .on_change(move |checked, _, cx| {
                            let checked = *checked;
                            let _ = view.update(cx, |view, cx| on_heatmap(view, checked, cx));
                        }),
                    ),
            )
    }

    /// The buttons of the usual stats.
    fn render_stat_picks<V: 'static>(
        &self,
        on_metric: fn(&mut V, PowerMetric, &mut Context<V>),
        cx: &Context<V>,
    ) -> impl IntoElement {
        let buttons = STAT_PICKS
            .iter()
            .enumerate()
            .map(|(index, &(label, stat))| {
                let metric = PowerMetric::Stat(stat.to_owned());
                Button::new(("node-power-pick", index), label)
                    .pressed(*self.metric() == metric)
                    .flex_1()
                    .justify_center()
                    .on_click(
                        cx.listener(move |view, _, _, cx| on_metric(view, metric.clone(), cx)),
                    )
            });
        segments("node-power-picks", buttons, cx)
    }

    fn render_depth(&self, cx: &App) -> gpui::Stateful<gpui::Div> {
        let theme = Theme::get(cx);
        let is_custom = matches!(self.depth, PowerDepth::Custom(_));
        div()
            .id("node-power-depth-wrap")
            .flex()
            .items_center()
            .gap(px(8.))
            .tooltip(|_, cx| cx.new(|_| TextTooltip(DEPTH_HELP.into())).into())
            .child(div().text_color(theme.colors.text_muted).child("Depth"))
            .child(div().w(px(78.)).child(self.depth_select.clone()))
            .when(is_custom, |row| {
                row.child(div().w(px(44.)).child(self.custom_depth_input.clone()))
            })
    }
}
