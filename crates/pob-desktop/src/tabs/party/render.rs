//! Two independently scrolling columns of Party controls, summaries, and editors.

use gpui::{Context, FontWeight, IntoElement, Render, Role, Window, div, prelude::*, px, relative};
use pob_core::build_xml::PartyBox;
use pob_session::views::party_view::{PartyBoxView, PartyView};
use rubigo::{Scrollbar, Theme};

use super::PartyTab;
use crate::widgets::form::muted;

const NOTES: &str = "To import a build it must be exported with \"Export support\" enabled in the import/export tab\nAuras with the highest effect will take priority, your curses will take priority over a support's\n\nAll of these effects can be found in the Calcs tab";
const EDITOR_HEIGHT: f32 = 106.;
const COLUMNS: [&[PartyBox]; 2] = [
    &[PartyBox::Aura, PartyBox::Warcry, PartyBox::Link],
    &[
        PartyBox::PartyMemberStats,
        PartyBox::EnemyConditions,
        PartyBox::EnemyMods,
        PartyBox::Curse,
    ],
];
const DEFAULT_GROWING: [PartyBox; 2] = [PartyBox::Aura, PartyBox::Curse];

impl PartyTab {
    fn column(&self, index: usize, party: &PartyView, cx: &Context<Self>) -> impl IntoElement {
        let names = COLUMNS[index];
        let growing = self
            .focused
            .filter(|name| names.contains(name))
            .unwrap_or(DEFAULT_GROWING[index]);
        let scroll = &self.scroll[index];
        div()
            .relative()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .id(("party-column", index))
                    .flex()
                    .flex_col()
                    .size_full()
                    .gap(px(8.))
                    .overflow_y_scroll()
                    .track_scroll(scroll)
                    .when(index == 0, |column| {
                        column
                            .child(div().flex_none().child(NOTES))
                            .child(self.import_form(party, cx))
                            .child(Self::effect_controls(party, cx))
                    })
                    .children(names.iter().filter_map(|&name| {
                        let view = party
                            .boxes
                            .iter()
                            .find(|view| view.name == name.xml_name())?;
                        Some(self.party_box(name, view, name == growing))
                    })),
            )
            .child(
                Scrollbar::vertical(("party-column-scrollbar", index), scroll)
                    .overlay()
                    .auto_hide(),
            )
    }

    fn party_box(&self, name: PartyBox, view: &PartyBoxView, grows: bool) -> impl IntoElement {
        let editor = self.editors.area(name);
        let grows = grows && editor.is_some();
        let section = div()
            .id(name.xml_name())
            .role(Role::Region)
            .aria_label(view.label.clone())
            .flex()
            .flex_col()
            .when_else(grows, Styled::flex_1, Styled::flex_none)
            .child(
                div()
                    .id("party-box-heading")
                    .role(Role::Heading)
                    .debug_selector(move || format!("party-heading-{}", name.xml_name()))
                    .mt(px(8.))
                    .mb(px(4.))
                    .flex_none()
                    .text_size(px(16.38))
                    .font_weight(FontWeight::BOLD)
                    .child(view.label.clone()),
            );
        match editor {
            Some(editor) => section.child(
                div()
                    .debug_selector(move || name.xml_name().to_owned())
                    .min_h(px(EDITOR_HEIGHT))
                    .when_else(grows, Styled::flex_1, |el| el.h(px(EDITOR_HEIGHT)))
                    .child(editor.clone()),
            ),
            None => section.child(summary(view)),
        }
    }
}

fn summary(view: &PartyBoxView) -> impl IntoElement {
    div()
        .id("party-summary")
        .role(Role::List)
        .flex()
        .flex_col()
        .children(view.summary.iter().enumerate().map(|(index, line)| {
            div()
                .id(("party-summary-line", index))
                .role(Role::ListItem)
                .flex()
                .gap(px(5.))
                .child("•")
                .child(div().min_w_0().child(line.clone()))
        }))
}

impl Render for PartyTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let panel = div()
            .id("party-tab")
            .flex()
            .flex_1()
            .min_h_0()
            .gap(px(16.))
            .p(px(16.))
            .overflow_hidden()
            .text_size(theme.text.size)
            .line_height(relative(theme.text.line_height));
        match self.session.read(cx).build() {
            Some(build) => {
                panel.children((0..COLUMNS.len()).map(|i| self.column(i, &build.party, cx)))
            }
            None => panel.child(muted("Import a build to add the buffs of a party.", cx)),
        }
    }
}
