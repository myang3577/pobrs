//! When the node power of the tree calculates: after a change of its controls, its list, the panel,
//! or the build.

use gpui::{App, Context};
use pob_build::PowerMetric;

use crate::tabs::tree::TreeTab;

impl TreeTab {
    /// Opens the list of the best passives and starts its calculation, or closes it.
    pub(crate) fn set_power_list(&mut self, open: bool, cx: &mut Context<Self>) {
        self.power.set_list_open(open, cx);
        self.on_power_settings_changed(cx);
    }

    pub(super) fn select_power_metric(&mut self, metric: PowerMetric, cx: &mut Context<Self>) {
        self.power.select_metric(metric, cx);
        self.on_power_settings_changed(cx);
    }

    /// Follows the panel: a closed panel stops the calculation of its list.
    pub(crate) fn on_panel_toggled(&mut self, cx: &mut Context<Self>) {
        self.hover_power_row(None, cx);
        self.on_power_settings_changed(cx);
    }

    pub(crate) fn on_power_settings_changed(&mut self, cx: &mut Context<Self>) {
        self.sync_power_report(cx);
        self.refresh_power(cx);
        self.refresh_overlay_marks();
        cx.notify();
    }

    fn on_power_loaded(&mut self, cx: &mut Context<Self>) {
        self.power_report.clear_hover();
        self.refresh_overlay_marks();
        cx.notify();
    }

    /// Shows or hides the gain of each passive as a heat map on the tree.
    pub(crate) fn set_power_shown(&mut self, shown: bool, cx: &mut Context<Self>) {
        self.power.set_heatmap_shown(shown);
        self.on_power_settings_changed(cx);
    }

    /// Ends the selection of a row that the build, the stat, or the list no longer fits.
    pub(crate) fn sync_power_report(&mut self, cx: &App) {
        let session = self.session.read(cx);
        let build = session.build();
        self.power_report.sync(
            session.build_generation(),
            self.power.metric(),
            self.power.list_open(),
            |id| build.is_some_and(|build| build.allocated_nodes.contains(&id)),
        );
    }

    pub(crate) fn refresh_power(&mut self, cx: &mut Context<Self>) {
        self.power.refresh(
            &self.session,
            self.alloc_mode,
            |t: &mut Self| &mut t.power,
            Self::on_power_loaded,
            cx,
        );
    }
}
