//! The defenses panel: the resistances with their caps, and the avoidance and mitigation numbers
//! of the stats list.

use gpui::{AnyElement, Context, div, prelude::*, px};
use pob_build::SidebarRow;
use pob_session::BuildView;
use rubigo::{IconName, Theme};

use super::OverviewTab;
use super::parts::{Figure, figure, figure_row, note, panel};
use super::survival::{DAMAGE_TYPES, whole};
use crate::rail::Page;
use crate::tabs::TabId;
use crate::widgets::colors::{tone_color, warn};

/// The avoidance and mitigation numbers, in the order of the stats list.
const MITIGATION: [&str; 14] = [
    "Evasion",
    "EvadeChance",
    "MeleeEvadeChance",
    "ProjectileEvadeChance",
    "SpellEvadeChance",
    "SpellProjectileEvadeChance",
    "DeflectChance",
    "Armour",
    "PhysicalDamageReduction",
    "EffectiveBlockChance",
    "EffectiveSpellBlockChance",
    "AttackDodgeChance",
    "SpellDodgeChance",
    "EffectiveSpellSuppressionChance",
];

/// A resistance with its cap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Resistance {
    name: &'static str,
    tone: &'static str,
    pub(super) text: String,
    /// The cap, with the resistance over it in parentheses, as in the stats list. An immune
    /// character has no cap.
    pub(super) detail: String,
    pub(super) is_low: bool,
}

/// The defenses of the character.
#[derive(Debug, Default)]
pub(super) struct Defenses {
    pub(super) resistances: Vec<Resistance>,
    pub(super) mitigation: Vec<Figure>,
}

impl Defenses {
    /// The defenses are empty when the build is not calculated.
    pub(super) fn of(build: &BuildView) -> Self {
        let rows = || build.sidebar.player.iter().flatten();
        let stat = |key: &str| build.stats.get(key).copied();
        let resistances = DAMAGE_TYPES
            .iter()
            .filter_map(|damage| {
                let key = format!("{}Resist", damage.name);
                let immune = format!("{key}:Immune");
                let (value, cap) = (stat(&key)?, stat(&format!("{key}Max"))?);
                let is_immune = rows().any(|row| row.key == immune);
                let over = rows()
                    .find(|row| row.key == key)
                    .and_then(|row| row.note.clone());
                let (text, detail) = if is_immune {
                    ("Immune".to_owned(), String::new())
                } else {
                    let over = over.map_or_default(|over| format!(" ({over})"));
                    let cap = format!("cap {}%{over}", whole(cap));
                    (format!("{}%", whole(value)), cap)
                };
                Some(Resistance {
                    name: damage.name,
                    tone: damage.tone,
                    text,
                    detail,
                    is_low: value < cap && !is_immune,
                })
            })
            .collect();
        let is_shown = |row: &&SidebarRow| {
            MITIGATION.contains(&row.key.as_str()) && stat(&row.key).is_some_and(|value| value > 0.)
        };
        Self {
            resistances,
            mitigation: rows()
                .filter(is_shown)
                .map(|row| Figure {
                    label: row.label.clone(),
                    text: row.text.clone(),
                    tone: None,
                })
                .collect(),
        }
    }
}

pub(super) fn render_defenses(defenses: &Defenses, cx: &Context<OverviewTab>) -> AnyElement {
    let theme = Theme::get(cx);
    let resistances = defenses.resistances.iter().map(|resistance| {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(80.))
            .child(figure(
                &resistance.text,
                resistance.name,
                tone_color(Some(resistance.tone), theme.colors.text),
                false,
                theme,
            ))
            .child(
                note(resistance.detail.clone(), theme)
                    .text_size(theme.text.small)
                    .when(resistance.is_low, |detail| detail.text_color(warn())),
            )
    });
    let mitigation = defenses
        .mitigation
        .iter()
        .map(|item| figure(&item.text, &item.label, theme.colors.text, false, theme));
    panel("Defenses", IconName::Shield, Page::Tab(TabId::Tree).hue())
        .child(
            div()
                .debug_selector(|| "overview-defenses".to_owned())
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(div().flex().flex_wrap().gap(px(6.)).children(resistances))
                .when(!defenses.mitigation.is_empty(), |body| {
                    body.child(figure_row().children(mitigation))
                }),
        )
        .into_any_element()
}
