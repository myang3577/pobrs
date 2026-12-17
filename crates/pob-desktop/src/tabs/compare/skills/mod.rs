//! The skills view of the Compare tab.

use gpui::{Context, Entity, IntoElement, Render, Window, div};

use super::ComparedBuilds;

/// The skills view of the Compare tab.
pub(crate) struct CompareSkills {
    model: Entity<ComparedBuilds>,
}

impl CompareSkills {
    /// The view of the builds of `model`.
    pub(crate) fn new(
        model: Entity<ComparedBuilds>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Self {
        Self { model }
    }
}

impl Render for CompareSkills {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _ = self.model.read(cx);
        div()
    }
}
