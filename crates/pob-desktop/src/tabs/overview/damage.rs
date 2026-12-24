//! The damage panel: the main damage number of the stats list and the parts that make it.

use gpui::{AnyElement, Context, div, prelude::*, px};
use pob_format::{localize_number, number_locale};
use pob_session::BuildView;
use rubigo::{IconName, Theme};

use super::parts::{Bar, Figure, figure, figure_row, go, note, panel, text_width};
use super::{OverviewEvent, OverviewTab};
use crate::dialogs::quick_switcher::SwitcherTarget;
use crate::rail::Page;
use crate::sidebar::MainDamage;
use crate::tabs::TabId;

/// The numbers of one use of the skill. A hit chance of 100% does not show.
const FIGURES: [&str; 6] = [
    "AverageDamage",
    "Speed",
    "HitSpeed",
    "PreEffectiveCritChance",
    "CritMultiplier",
    "HitChance",
];
/// The damage over time that `TotalDotDPS` adds up.
const DOTS: [&str; 10] = [
    "TotalDot",
    "BleedDPS",
    "CorruptingBloodDPS",
    "IgniteDPS",
    "BurningGroundDPS",
    "MirageBurningGroundDPS",
    "PoisonDPS",
    "CausticGroundDPS",
    "MirageCausticGroundDPS",
    "DecayDPS",
];
/// The parts of the combined DPS besides the hits and the damage over time.
const EXTRAS: [&str; 4] = ["ImpaleDPS", "MirageDPS", "CullingDPS", "ReservationDPS"];
/// The most parts that show.
const MAX_PARTS: usize = 6;

/// A part of the main damage number.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct DamagePart {
    pub(super) label: String,
    /// The part of the skill, or the skill of the minion.
    detail: Option<String>,
    pub(super) text: String,
    /// The length of its bar: 1 for the largest part.
    pub(super) share: f32,
}

/// The damage of the main skill, or of the skills in Full DPS.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Damage {
    pub(super) main: Figure,
    pub(super) is_minion: bool,
    /// The skill that the figures are of, when the main number is of more skills.
    figures_of: Option<String>,
    pub(super) figures: Vec<Figure>,
    pub(super) parts: Vec<DamagePart>,
    /// The parts that do not show.
    pub(super) hidden_parts: usize,
}

impl Damage {
    /// `None` when the build is not calculated or deals no damage.
    pub(super) fn of(build: &BuildView) -> Option<Self> {
        let main = MainDamage::of(&build.sidebar)?;
        let is_full = main.output() == "FullDPS";
        let mut parts = match main.output() {
            "FullDPS" => main
                .skills()
                .map(|row| part(&row.label, row.skill_part.clone(), row.text.clone()))
                .collect(),
            "CombinedDPS" => combined_parts(&main, build),
            _ => Vec::new(),
        };
        // One part is the main number again.
        if parts.len() < 2 {
            parts.clear();
        }
        let values: Vec<f64> = parts.iter().map(|part| value(&part.text)).collect();
        let largest = values.iter().copied().fold(0., f64::max);
        for (part, value) in parts.iter_mut().zip(values) {
            part.share = share(value, largest);
        }
        let hidden_parts = parts.len().saturating_sub(MAX_PARTS);
        parts.truncate(MAX_PARTS);
        Some(Self {
            main: Figure {
                label: main.row.label.clone(),
                text: main.row.text.clone(),
                tone: None,
            },
            is_minion: main.is_minion,
            figures_of: is_full.then(|| main_skill_name(build)).flatten(),
            figures: FIGURES
                .iter()
                .filter_map(|name| main.find(name))
                .filter(|row| !(row.key.ends_with("HitChance") && row.text == "100%"))
                .map(|row| Figure {
                    label: row.label.clone(),
                    text: row.text.clone(),
                    tone: None,
                })
                .collect(),
            parts,
            hidden_parts,
        })
    }
}

/// `value` of `largest`, as the length of a bar.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a bar length needs no more precision than f32"
)]
pub(super) fn share(value: f64, largest: f64) -> f32 {
    if value >= largest {
        1.
    } else {
        (value / largest) as f32
    }
}

fn value(text: &str) -> f64 {
    number_locale().parse_formatted(text).unwrap_or(0.)
}

fn part(label: &str, detail: Option<String>, text: String) -> DamagePart {
    DamagePart {
        label: label.to_owned(),
        detail,
        text,
        share: 0.,
    }
}

/// The parts of the combined DPS: the hits, the damage over time, and the extras.
fn combined_parts(main: &MainDamage<'_>, build: &BuildView) -> Vec<DamagePart> {
    let row = |name: &str| {
        main.find(name)
            .map(|row| part(&row.label, None, row.text.clone()))
    };
    let dots = row("TotalDotDPS").map_or_else(
        || {
            DOTS.iter()
                .filter_map(|name| match *name {
                    // The stats list has the DPS of one poison, and the total counts them all.
                    "PoisonDPS" => all_poisons(main, build).or_else(|| row(name)),
                    _ => row(name),
                })
                .collect()
        },
        |total| vec![total],
    );
    row("TotalDPS")
        .into_iter()
        .chain(dots)
        .chain(EXTRAS.iter().filter_map(|name| row(name)))
        .collect()
}

fn all_poisons(main: &MainDamage<'_>, build: &BuildView) -> Option<DamagePart> {
    let actor = if main.is_minion { "Minion." } else { "" };
    let dps = build.stats.get(&format!("{actor}TotalPoisonDPS"))?;
    (*dps > 0.).then(|| {
        let text = localize_number(&format!("{dps:.1}"));
        part("Poison DPS", None, text)
    })
}

fn main_skill_name(build: &BuildView) -> Option<String> {
    let group = &build.skills[build.main_group_index()?];
    let index = usize::try_from(group.main_active_skill).ok()?.max(1) - 1;
    group.active_skills.get(index).cloned()
}

pub(super) fn render_damage(
    damage: Option<&Damage>,
    evaluated: bool,
    cx: &Context<OverviewTab>,
) -> AnyElement {
    let theme = Theme::get(cx);
    let hue = Page::Tab(TabId::Calcs).hue();
    let panel = panel("Damage", IconName::Swords, Page::Tab(TabId::Items).hue()).action(go(
        "overview-open-calcs",
        "Open calcs",
        IconName::Calculator,
        OverviewEvent::Open(SwitcherTarget::Page(Page::Tab(TabId::Calcs))),
        cx,
    ));
    let Some(damage) = damage else {
        return panel
            .child(note(
                if evaluated {
                    "The main skill deals no damage."
                } else {
                    "The damage needs the game data."
                },
                theme,
            ))
            .into_any_element();
    };
    let label = if damage.is_minion {
        format!("{} of the minion", damage.main.label)
    } else {
        damage.main.label.clone()
    };
    let figures = damage
        .figures
        .iter()
        .map(|item| figure(&item.text, &item.label, theme.colors.text, false, theme));
    let text_width = text_width(damage.parts.iter().map(|part| part.text.as_str()));
    let bars = damage.parts.iter().map(|part| {
        Bar {
            icon: None,
            label: &part.label,
            detail: part.detail.as_deref(),
            text: &part.text,
            text_width,
            share: part.share,
            color: hue,
            colored_label: false,
        }
        .render(theme)
    });
    panel
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(
                    figure(&damage.main.text, &label, theme.colors.text, true, theme)
                        .debug_selector(|| "overview-main-damage".to_owned()),
                )
                .when(!damage.parts.is_empty(), |body| {
                    body.child(
                        div()
                            .debug_selector(|| "overview-damage-parts".to_owned())
                            .flex()
                            .flex_col()
                            .gap(px(7.))
                            .children(bars)
                            .children(
                                (damage.hidden_parts > 0).then(|| {
                                    note(format!("and {} more", damage.hidden_parts), theme)
                                }),
                            ),
                    )
                })
                .when(!damage.figures.is_empty(), |body| {
                    body.children(
                        damage
                            .figures_of
                            .as_ref()
                            .map(|skill| note(format!("{skill}:"), theme).mb(px(-8.))),
                    )
                    .child(figure_row().children(figures))
                }),
        )
        .into_any_element()
}
