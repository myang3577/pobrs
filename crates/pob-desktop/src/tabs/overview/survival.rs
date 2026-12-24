//! The survival panel: the largest hit of each damage type that the character survives, and the
//! pools that take the damage.

use gpui::{AnyElement, Context, FontWeight, div, prelude::*, px};
use pob_core::Game;
use pob_format::localize_number;
use pob_session::BuildView;
use rubigo::{IconName, Theme};

use super::damage::share;
use super::parts::{Bar, Figure, figure, figure_row, note, panel, text_width};
use super::{OverviewTab, capitalized, listed};
use crate::rail::Page;
use crate::tabs::TabId;
use crate::widgets::colors::tone_color;

/// A damage type: the start of its outputs, its color name, and its icon.
pub(super) struct DamageType {
    pub(super) name: &'static str,
    pub(super) tone: &'static str,
    pub(super) icon: IconName,
}

/// The damage types in game order.
pub(super) const DAMAGE_TYPES: [DamageType; 5] = [
    DamageType {
        name: "Physical",
        tone: "phys",
        icon: IconName::Sword,
    },
    DamageType {
        name: "Fire",
        tone: "fire",
        icon: IconName::Flame,
    },
    DamageType {
        name: "Cold",
        tone: "cold",
        icon: IconName::Snowflake,
    },
    DamageType {
        name: "Lightning",
        tone: "lightning",
        icon: IconName::Zap,
    },
    DamageType {
        name: "Chaos",
        tone: "chaos",
        icon: IconName::Skull,
    },
];

/// The largest hit of one damage type.
pub(super) struct LargestHit {
    damage: &'static DamageType,
    pub(super) text: String,
    share: f32,
}

/// What the character survives.
pub(super) struct Survival {
    pub(super) hits: Vec<LargestHit>,
    /// The weakest damage types in a sentence.
    pub(super) weakest: String,
    /// What the weakness means.
    pub(super) meaning: Option<String>,
    pub(super) pools: Vec<Figure>,
}

impl Survival {
    /// `None` when the build is not calculated.
    pub(super) fn of(build: &BuildView) -> Option<Self> {
        let values: Vec<(&'static DamageType, f64)> = DAMAGE_TYPES
            .iter()
            .filter_map(|damage| {
                let key = format!("{}MaximumHitTaken", damage.name);
                Some((damage, *build.stats.get(&key)?))
            })
            .collect();
        let least = values.iter().map(|(_, value)| *value).reduce(f64::min)?;
        // An immune damage type has no limit, so the finite hits set the length of the bars.
        let largest = values
            .iter()
            .map(|(_, value)| *value)
            .filter(|value| value.is_finite())
            .fold(0., f64::max);
        let weakest: Vec<&str> = values
            .iter()
            .filter(|(_, value)| whole(*value) == whole(least))
            .map(|(damage, _)| damage.name)
            .collect();
        let (weakest, meaning) = weakness(&weakest, values.len(), least);
        Some(Self {
            hits: values
                .iter()
                .map(|(damage, value)| LargestHit {
                    damage,
                    text: whole(*value),
                    share: share(*value, largest),
                })
                .collect(),
            weakest,
            meaning,
            pools: pools(build),
        })
    }
}

fn weakness(weakest: &[&str], types: usize, least: f64) -> (String, Option<String>) {
    let names: Vec<String> = weakest.iter().map(|name| name.to_lowercase()).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    if !least.is_finite() {
        return ("No hit kills the character.".to_owned(), None);
    }
    if weakest.len() == types {
        return (
            "No damage type is weaker than the others.".to_owned(),
            Some(format!("A hit of more than {} kills you.", whole(least))),
        );
    }
    let list = capitalized(&listed(&names));
    let sentence = if weakest.len() == 1 {
        format!("{list} is the weak point.")
    } else {
        format!("{list} are the weak points.")
    };
    let hit = names.first().copied().unwrap_or_default();
    let meaning = if weakest.len() == 1 {
        format!("A {hit} hit of more than {} kills you.", whole(least))
    } else {
        format!("One hit of more than {} kills you.", whole(least))
    };
    (sentence, Some(meaning))
}

/// `value` without decimals, in the number format of the user.
pub(super) fn whole(value: f64) -> String {
    if value.is_finite() {
        localize_number(&format!("{value:.0}"))
    } else {
        "No limit".to_owned()
    }
}

/// The effective hit pool and the pools that take the damage. Life always shows; the build has
/// the others when they are not zero, and mana only when it takes damage.
fn pools(build: &BuildView) -> Vec<Figure> {
    let stat = |key: &str| build.stats.get(key).copied().unwrap_or(0.);
    let any = |ending: &str| {
        build
            .stats
            .iter()
            .any(|(key, value)| is_shared_or_typed(key, ending) && *value > 0.)
    };
    let ward = match build.game {
        Game::Poe1 => "Ward",
        Game::Poe2 => "Runic Ward",
    };
    let mana = if any("MindOverMatter") {
        stat("Mana")
    } else {
        0.
    };
    [
        ("Effective hit pool", stat("TotalEHP"), None),
        ("Life", stat("Life"), Some("life")),
        ("Energy shield", stat("EnergyShield"), Some("es")),
        (ward, stat("Ward"), Some("ward")),
        ("Mana", mana, Some("mana")),
        ("Guard", stat("sharedGuardAbsorb"), None),
        ("Aegis", stat("sharedAegis"), None),
    ]
    .into_iter()
    .filter(|(label, value, _)| *value > 0. || *label == "Life")
    .map(|(label, value, tone)| Figure {
        label: label.to_owned(),
        text: whole(value),
        tone,
    })
    .collect()
}

/// Whether `key` is `sharedX` or `FireX` for the ending `X`.
fn is_shared_or_typed(key: &str, ending: &str) -> bool {
    key.strip_suffix(ending).is_some_and(|start| {
        start == "shared" || DAMAGE_TYPES.iter().any(|damage| damage.name == start)
    })
}

pub(super) fn render_survival(
    survival: Option<&Survival>,
    cx: &Context<OverviewTab>,
) -> AnyElement {
    let theme = Theme::get(cx);
    let panel = panel(
        "Largest hit you survive",
        IconName::Shield,
        Page::Atlas.hue(),
    );
    let Some(survival) = survival else {
        return panel
            .child(note("The largest hits need the game data.", theme))
            .into_any_element();
    };
    let text_width = text_width(survival.hits.iter().map(|hit| hit.text.as_str()));
    let bars = survival.hits.iter().map(|hit| {
        Bar {
            icon: Some(hit.damage.icon),
            label: hit.damage.name,
            detail: None,
            text: &hit.text,
            text_width,
            share: hit.share,
            color: tone_color(Some(hit.damage.tone), theme.colors.text),
            colored_label: true,
        }
        .render(theme)
    });
    let pools = survival.pools.iter().map(|pool| {
        figure(
            &pool.text,
            &pool.label,
            tone_color(pool.tone, theme.colors.text),
            false,
            theme,
        )
    });
    panel
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(
                    div()
                        .debug_selector(|| "overview-weakest".to_owned())
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(survival.weakest.clone()),
                        )
                        .children(survival.meaning.clone().map(|text| note(text, theme))),
                )
                .child(div().flex().flex_col().gap(px(7.)).children(bars))
                .child(figure_row().children(pools)),
        )
        .into_any_element()
}

/// The page of the gear, where the user changes most defenses.
pub(super) const GEAR_PAGE: Page = Page::Tab(TabId::Items);
