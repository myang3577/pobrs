//! The short view of a Party box: its effects with their strength, and their count.

use gpui::{Div, FontWeight, IntoElement, Role, div, prelude::*};
use pob_core::build_xml::PartyBox;
use pob_session::views::party_view::PartyBoxView;
use rubigo::Theme;

/// A line of the short view.
#[derive(Debug, PartialEq, Eq)]
enum Line<'a> {
    /// A buff, a curse, or an enemy modifier with its strength or its kinds.
    Effect { name: &'a str, value: String },
    /// The title of the modifiers below it.
    Title(&'a str),
    /// A modifier without a buff.
    Modifier(&'a str),
}

/// The words for `True <type>`, which upstream shows for each modifier of an enemy effect.
fn modifier_kind(part: &str) -> &str {
    match part {
        "True BASE" => "added",
        "True INC" => "increased",
        "True MORE" => "more",
        "True" => "on",
        _ => part,
    }
}

fn parse(line: &str) -> Line<'_> {
    if let Some(modifier) = line.strip_prefix("  ") {
        return Line::Modifier(modifier);
    }
    match line {
        "extraAuras:" => Line::Title("Extra aura modifiers"),
        "otherEffects:" => Line::Title("Other effects"),
        _ => {
            let (name, value) = line.rsplit_once(':').unwrap_or((line, ""));
            Line::Effect {
                name,
                value: value
                    .split(',')
                    .map(|part| modifier_kind(part.trim()))
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join(", "),
            }
        }
    }
}

/// The lines of the text of a box that has one effect in each line.
fn text_lines(view: &PartyBoxView) -> impl Iterator<Item = &str> {
    view.text.lines().filter(|line| !line.is_empty())
}

/// How many effects the box `name` has.
pub(super) fn count(name: PartyBox, view: &PartyBoxView) -> usize {
    match name {
        PartyBox::PartyMemberStats | PartyBox::EnemyConditions => text_lines(view).count(),
        _ => view
            .summary
            .iter()
            .filter(|line| !matches!(parse(line), Line::Title(_)))
            .count(),
    }
}

/// The effects of the box `name`, one on each line. `None` for a box without a short view.
pub(super) fn render(
    name: PartyBox,
    view: &PartyBoxView,
    theme: &Theme,
) -> Option<impl IntoElement + use<>> {
    let lines: Vec<_> = if name == PartyBox::EnemyConditions {
        text_lines(view)
            .map(|line| Line::Effect {
                name: line.trim_start_matches("Condition:"),
                value: String::new(),
            })
            .collect()
    } else {
        view.summary.iter().map(|line| parse(line)).collect()
    };
    if lines.is_empty() {
        return None;
    }
    Some(
        div()
            .id("party-summary")
            .role(Role::List)
            .flex()
            .flex_col()
            .children(lines.into_iter().enumerate().map(|(index, line)| {
                row(line, theme)
                    .id(("party-summary-line", index))
                    .role(Role::ListItem)
            })),
    )
}

fn row(line: Line<'_>, theme: &Theme) -> Div {
    let row = div().flex().justify_between().gap(theme.space.md);
    match line {
        Line::Effect { name, value } => row
            .py(theme.space.xxs)
            .border_t(theme.border.width)
            .border_color(theme.colors.hairline)
            .child(div().min_w_0().child(name.to_owned()))
            .child(
                div()
                    .flex_none()
                    .max_w_1_2()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(value),
            ),
        Line::Title(title) => row
            .pt(theme.space.sm)
            .font_weight(FontWeight::SEMIBOLD)
            .child(title.to_owned()),
        Line::Modifier(text) => row
            .text_color(theme.colors.text_muted)
            .child(div().min_w_0().child(text.to_owned())),
    }
}

#[cfg(test)]
mod tests {
    use pob_session::views::party_view::PartyBoxView;

    use super::{Line, PartyBox, count, parse};

    fn view(text: &str, summary: &[&str]) -> PartyBoxView {
        PartyBoxView {
            name: String::new(),
            label: String::new(),
            text: text.to_owned(),
            summary: summary.iter().map(|&line| line.to_owned()).collect(),
        }
    }

    #[test]
    fn reads_the_effect_and_the_modifiers_without_a_buff() {
        assert_eq!(
            parse("Haste: 132%"),
            Line::Effect {
                name: "Haste",
                value: "132%".to_owned()
            }
        );
        assert_eq!(
            parse("Shock: True INC,  True , "),
            Line::Effect {
                name: "Shock",
                value: "increased, on".to_owned()
            }
        );
        assert_eq!(parse("otherEffects:"), Line::Title("Other effects"));
        assert_eq!(
            parse("  BASE ColdResist: 10"),
            Line::Modifier("BASE ColdResist: 10")
        );
    }

    #[test]
    fn counts_the_effects_without_the_titles() {
        let auras = [
            "Haste: 132%",
            "Wrath: 100%",
            "extraAuras:",
            "  BASE Life: 10",
        ];
        assert_eq!(count(PartyBox::Aura, &view("Haste\n132", &auras)), 3);
        let stats = view("Life=5000\n\nES=20", &[]);
        assert_eq!(count(PartyBox::PartyMemberStats, &stats), 2);
        let no_curses = view("--- Curse Limit ---\n1", &[]);
        assert_eq!(count(PartyBox::Curse, &no_curses), 0);
    }
}
