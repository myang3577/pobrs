//! The Party page: the import, the controls of all effects, and one panel for each kind of
//! effect.

use gpui::{Context, IntoElement, Render, Role, Window, div, prelude::*, px, relative};
use pob_core::build_xml::PartyBox;
use pob_session::views::party_view::{PartyBoxView, PartyView};
use rubigo::{Chip, Panel, ScrollArea, ScrollAxes, Scrollbar, Theme};

use super::editors::PartyEditors;
use super::subject::subject;
use super::{PartyTab, summary};
use crate::widgets::form::muted;

/// The boxes of the two columns.
const COLUMNS: [&[PartyBox]; 2] = [
    &[PartyBox::Aura, PartyBox::Warcry, PartyBox::Link],
    &[
        PartyBox::Curse,
        PartyBox::EnemyConditions,
        PartyBox::EnemyMods,
        PartyBox::PartyMemberStats,
    ],
];
/// Lowest width of a column. A narrower page puts one column below the other.
const COLUMN_MIN_WIDTH: f32 = 320.;
/// Greatest width of the page content.
const PAGE_WIDTH: f32 = 1100.;
const GAP: f32 = 14.;

impl PartyTab {
    fn columns(&self, party: &PartyView, cx: &Context<Self>) -> impl IntoElement {
        let column = |names: &[PartyBox]| {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w(px(COLUMN_MIN_WIDTH))
                .gap(px(GAP))
                .children(names.iter().filter_map(|&name| {
                    let view = party
                        .boxes
                        .iter()
                        .find(|view| view.name == name.xml_name())?;
                    Some(self.party_box(name, view, cx))
                }))
        };
        div()
            .flex()
            .flex_none()
            .flex_wrap()
            .gap(px(GAP))
            .children(COLUMNS.map(column))
    }

    fn party_box(
        &self,
        name: PartyBox,
        view: &PartyBoxView,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let theme = Theme::get(cx);
        let subject = subject(name);
        let count = summary::count(name, view);
        let content = match self.editors.area(name) {
            Some(editor) => Some(
                div()
                    .debug_selector(move || name.xml_name().to_owned())
                    .h(PartyEditors::height(editor, cx))
                    .child(editor.clone())
                    .into_any_element(),
            ),
            None => summary::render(name, view, theme).map(IntoElement::into_any_element),
        };
        div()
            .id(name.xml_name())
            .debug_selector(move || format!("party-panel-{}", name.xml_name()))
            .role(Role::Region)
            .aria_label(view.label.clone())
            .child(
                Panel::new(view.label.clone())
                    .icon(subject.icon, subject.color)
                    .action(if count == 0 {
                        Chip::new("None").text_color(theme.colors.text_muted)
                    } else {
                        Chip::new(count.to_string())
                    })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(10.))
                            .child(muted(subject.sentence, cx))
                            .children(content),
                    ),
            )
    }
}

impl Render for PartyTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let page = div()
            .id("party-tab")
            .relative()
            .flex()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .text_size(theme.text.size)
            .line_height(relative(theme.text.line_height));
        let Some(build) = self.session.read(cx).build() else {
            return page
                .p(px(16.))
                .child(muted("Import a build to add a party member.", cx));
        };
        let party = &build.party;
        page.child(
            div()
                .scroll_area("party-page", ScrollAxes::Vertical, &self.scroll)
                .size_full()
                .p(px(16.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .w_full()
                        .max_w(px(PAGE_WIDTH))
                        .gap(px(GAP))
                        .child(self.import_panel(party, cx))
                        .child(Self::effects_panel(party, cx))
                        .child(self.columns(party, cx)),
                ),
        )
        .child(
            Scrollbar::vertical("party-page-scrollbar", &self.scroll)
                .overlay()
                .auto_hide(),
        )
    }
}
