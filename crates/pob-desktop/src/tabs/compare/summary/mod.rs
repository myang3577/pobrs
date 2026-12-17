//! The summary view of the Compare tab.

use gpui::{Context, Entity, IntoElement, Render, Window, div};

use super::ComparedBuilds;

/// The summary view of the Compare tab.
pub(crate) struct CompareSummary {
    model: Entity<ComparedBuilds>,
}

impl CompareSummary {
    /// The view of the builds of `model`.
    pub(crate) fn new(
        model: Entity<ComparedBuilds>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Self {
        Self { model }
    }
}

impl Render for CompareSummary {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _ = self.model.read(cx);
        div()
    }
}
