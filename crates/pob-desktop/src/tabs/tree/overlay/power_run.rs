//! When the node power of the tree calculates: after a change of its controls or the build.

use gpui::{App, Context};
use pob_build::PowerMetric;

use crate::tabs::tree::TreeTab;

impl TreeTab {
    pub(super) fn select_power_metric(&mut self, metric: PowerMetric, cx: &mut Context<Self>) {
        self.power.select_metric(metric, cx);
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

    /// Turns the node power on or off: the heat map on the tree and the panel with the list of the
    /// best passives.
    pub(crate) fn set_power_shown(&mut self, shown: bool, cx: &mut Context<Self>) {
        self.power.set_shown(shown);
        self.on_power_settings_changed(cx);
    }

    /// Ends the selection of a row that the build, or the stat no longer fits.
    pub(crate) fn sync_power_report(&mut self, cx: &App) {
        let session = self.session.read(cx);
        let build = session.build();
        self.power_report.sync(
            session.build_generation(),
            self.power.metric(),
            self.power.shown(),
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
