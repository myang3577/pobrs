//! The list of the subjects of the Calcs tab, each with an icon and its main value. While the
//! search has text, the list shows the number of matches of each subject.

use gpui::{Context, Div, FontWeight, Role, Stateful, accesskit::Toggled, div, prelude::*, px};
use pob_build::CalcSectionView;
use pob_format::search::SearchQuery;
use pob_session::views::calcs_tab::{CalcSubject, match_count};
use rubigo::{FocusableRow, Icon, IconName, Panel, ScrollArea, ScrollAxes, Scrollbar, Theme};

use super::card::value_text;
use super::effects::EffectLine;
use super::popup::BreakdownPopup;
use super::{CalcsTab, accent};

const LIST_WIDTH: f32 = 244.0;

const fn icon(subject: CalcSubject) -> IconName {
    match subject {
        CalcSubject::Damage => IconName::Swords,
        CalcSubject::Speed => IconName::Gauge,
        CalcSubject::Crits => IconName::Crosshair,
        CalcSubject::Ailments => IconName::Flame,
        CalcSubject::Skill => IconName::Gem,
        CalcSubject::DamageTaken => IconName::ShieldAlert,
        CalcSubject::Resistances => IconName::ShieldHalf,
        CalcSubject::Defense => IconName::Shield,
        CalcSubject::LifeAndMana => IconName::Heart,
        CalcSubject::EnergyShield => IconName::Zap,
        CalcSubject::Attributes => IconName::BicepsFlexed,
        CalcSubject::Charges => IconName::BatteryCharging,
        CalcSubject::Flasks => IconName::FlaskConical,
        CalcSubject::Effects => IconName::Sparkles,
    }
}

/// What the page can show: the sections of the skill, and the effects that apply.
#[derive(Clone, Copy)]
pub(super) struct Content<'a> {
    pub(super) sections: &'a [CalcSectionView],
    pub(super) effects: &'a [EffectLine],
}

impl Content<'_> {
    fn has(self, subject: CalcSubject) -> bool {
        match subject {
            CalcSubject::Effects => !self.effects.is_empty(),
            _ => !subject.sections(self.sections).is_empty(),
        }
    }

    /// The subjects with something to show.
    fn subjects(self) -> impl Iterator<Item = CalcSubject> {
        CalcSubject::ALL
            .into_iter()
            .filter(move |&subject| self.has(subject))
    }

    /// The subject to show for the choice `chosen`: the first one when a skill has nothing for
    /// the choice.
    pub(super) fn shown_subject(self, chosen: CalcSubject) -> CalcSubject {
        if self.has(chosen) {
            chosen
        } else {
            self.subjects().next().unwrap_or(chosen)
        }
    }

    /// The number of rows of `subject` that `search` finds.
    pub(super) fn matches(self, subject: CalcSubject, search: &SearchQuery) -> usize {
        match subject {
            CalcSubject::Effects => {
                let matches = |effect: &&EffectLine| effect.matches(search);
                self.effects.iter().filter(matches).count()
            }
            _ => subject
                .sections(self.sections)
                .into_iter()
                .map(|section| match_count(section, search))
                .sum(),
        }
    }
}

impl CalcsTab {
    /// Shows `subject` from its top, without the search.
    pub fn show_subject(&mut self, subject: CalcSubject, cx: &mut Context<Self>) {
        self.subject = subject;
        self.search.update(cx, |input, cx| input.set_text("", cx));
        self.scroll.set_offset(gpui::Point::default());
        self.popup.update(cx, BreakdownPopup::dismiss);
        cx.notify();
    }

    /// The chosen subject.
    #[must_use]
    pub const fn subject(&self) -> CalcSubject {
        self.subject
    }

    pub(super) fn render_subjects(&self, content: Content<'_>, cx: &Context<Self>) -> Panel {
        let search = self.search_query(cx);
        let shown = content.shown_subject(self.subject);
        let rows = content.subjects().map(|subject| {
            if search.is_empty() {
                let value = subject.value(content.sections);
                let value = value_text(&value, Theme::get(cx).colors.text);
                Self::render_subject(subject, subject == shown, false, value, cx)
            } else {
                let count = content.matches(subject, &search);
                let value = div().when(count > 0, |value| value.child(count.to_string()));
                Self::render_subject(subject, false, count == 0, value, cx)
            }
        });
        let list = div()
            .scroll_area(
                "calcs-subjects",
                ScrollAxes::Vertical,
                &self.subjects_scroll,
            )
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(2.))
            .children(rows);
        Panel::new("Sections")
            .icon(IconName::Calculator, accent())
            .w(px(LIST_WIDTH))
            .max_h_full()
            .flex_none()
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .min_h_0()
                    .child(list)
                    .child(
                        Scrollbar::vertical("calcs-subjects-scrollbar", &self.subjects_scroll)
                            .overlay()
                            .auto_hide(),
                    ),
            )
    }

    fn render_subject(
        subject: CalcSubject,
        selected: bool,
        dimmed: bool,
        value: Div,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let theme = Theme::get(cx);
        let hover = theme.controls.button.bg.hover;
        div()
            .id(("calcs-subject", subject as usize))
            .debug_selector(|| format!("calcs-subject-{subject:?}"))
            .role(Role::Button)
            .aria_label(subject.label())
            .aria_toggled(Toggled::from(selected))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .min_h(px(34.))
            .px(px(8.))
            .rounded(theme.border.radius)
            .focusable_row(theme)
            .cursor_pointer()
            .when(selected, |row| row.bg(theme.colors.selection_fill))
            .when(!selected, |row| row.hover(move |style| style.bg(hover)))
            .when(dimmed, |row| row.opacity(0.5))
            .on_click(cx.listener(move |tab, _, _, cx| tab.show_subject(subject, cx)))
            .child(Icon::new(icon(subject)).size(px(16.)).color(accent()))
            .child(div().flex_1().min_w_0().child(subject.label()))
            .child(
                value
                    .flex_none()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(theme.text.compact),
            )
    }
}
