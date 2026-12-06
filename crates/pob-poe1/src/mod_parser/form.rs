//! Modifier forms (`formList` in `ModParser.lua`): the number and verb at the core of a line.

use super::scan::{Captures, find_template};

/// Which skills added damage applies to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DamageScope {
    /// No restriction.
    Plain,
    /// Attacks only.
    Attacks,
    /// Spells only.
    Spells,
    /// Attacks and spells.
    Both,
}

/// Kind of a form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FormKind {
    /// `N% increased`.
    Inc,
    /// `N% reduced`.
    Red,
    /// `N% more`.
    More,
    /// `N% less`.
    Less,
    /// Added value, like `+N`.
    Base,
    /// `N% chance`.
    Chance,
    /// `gain N`.
    Gain,
    /// `lose N`.
    Lose,
    /// `penetrates N%`.
    Pen,
    /// Flat regeneration.
    RegenFlat,
    /// Percentage regeneration.
    RegenPercent,
    /// Added minimum and maximum damage.
    Damage(DamageScope),
}

/// A form that was found in the line.
pub(super) struct FormMatch {
    /// Form kind.
    pub kind: FormKind,
    /// Captures of the form template.
    pub caps: Captures,
    /// Line without the form.
    pub rest: String,
}

use DamageScope as D;
use FormKind as K;

/// `(template, kind, anchored)`. See [`super::scan::match_template`] for the syntax.
static FORMS: &[(&str, FormKind, bool)] = &[
    ("#% increased", K::Inc, true),
    ("#% faster", K::Inc, true),
    ("#% reduced", K::Red, true),
    ("#% slower", K::Red, true),
    ("#% more", K::More, true),
    ("#% less", K::Less, true),
    ("$%", K::Base, true),
    ("$", K::Base, true),
    ("$% to", K::Base, true),
    ("$ to", K::Base, true),
    ("~% of", K::Base, true),
    ("~ of", K::Base, true),
    ("$% base", K::Base, true),
    ("$ base", K::Base, true),
    ("~% additional", K::Base, true),
    ("~ additional", K::Base, true),
    ("#", K::Base, true),
    ("gain #% of", K::Gain, true),
    ("gains #% of", K::Gain, true),
    ("you gain #", K::Gain, true),
    ("gain #", K::Gain, true),
    ("lose #% of", K::Lose, true),
    ("loses #% of", K::Lose, true),
    ("you lose #", K::Lose, true),
    ("lose #", K::Lose, true),
    ("~% chance", K::Chance, true),
    ("~% additional chance", K::Chance, true),
    ("penetrates #% of enemy", K::Pen, false),
    ("penetrates #% of", K::Pen, false),
    ("penetrates #%", K::Pen, false),
    ("penetrate #%", K::Pen, false),
    ("# * regenerated per second", K::RegenFlat, true),
    ("regenerate # * per second", K::RegenFlat, true),
    ("#% * regenerated per second", K::RegenPercent, true),
    ("#% of * regenerated per second", K::RegenPercent, true),
    ("regenerate #% * per second", K::RegenPercent, true),
    ("regenerate #% of * per second", K::RegenPercent, true),
    ("regenerate #% of your * per second", K::RegenPercent, true),
    ("you regenerate #% of * per second", K::RegenPercent, true),
    ("# to # added @ damage", K::Damage(D::Plain), false),
    ("#-# added @ damage", K::Damage(D::Plain), false),
    ("# to # additional @ damage", K::Damage(D::Plain), false),
    ("#-# additional @ damage", K::Damage(D::Plain), false),
    ("# to # @ damage", K::Damage(D::Plain), true),
    ("adds # to # @ damage", K::Damage(D::Plain), false),
    ("adds #-# @ damage", K::Damage(D::Plain), false),
    (
        "adds # to # @ damage to attacks",
        K::Damage(D::Attacks),
        false,
    ),
    ("adds #-# @ damage to attacks", K::Damage(D::Attacks), false),
    ("adds # to # @ attack damage", K::Damage(D::Attacks), false),
    ("adds #-# @ attack damage", K::Damage(D::Attacks), false),
    ("# to # added attack @ damage", K::Damage(D::Attacks), false),
    (
        "adds # to # @ damage to spells",
        K::Damage(D::Spells),
        false,
    ),
    ("adds #-# @ damage to spells", K::Damage(D::Spells), false),
    ("adds # to # @ spell damage", K::Damage(D::Spells), false),
    ("adds #-# @ spell damage", K::Damage(D::Spells), false),
    ("# to # added spell @ damage", K::Damage(D::Spells), false),
    ("# to # spell @ damage", K::Damage(D::Spells), false),
    (
        "adds # to # @ damage to attacks and spells",
        K::Damage(D::Both),
        false,
    ),
    (
        "adds #-# @ damage to attacks and spells",
        K::Damage(D::Both),
        false,
    ),
    (
        "adds # to # @ damage to spells and attacks",
        K::Damage(D::Both),
        false,
    ),
    (
        "adds #-# @ damage to spells and attacks",
        K::Damage(D::Both),
        false,
    ),
    ("adds # to # @ damage to hits", K::Damage(D::Both), false),
    ("adds #-# @ damage to hits", K::Damage(D::Both), false),
];

/// Finds the best form: lowest start, then highest end, then longest template.
pub(super) fn scan_form(line: &str) -> Option<FormMatch> {
    let mut best: Option<(usize, usize, usize, FormKind, Captures)> = None;
    for (template, kind, anchored) in FORMS {
        let Some((caps, start, end)) = find_template(line, template, *anchored) else {
            continue;
        };
        let better = best.as_ref().is_none_or(|(bs, be, bl, _, _)| {
            start < *bs || (start == *bs && (end > *be || (end == *be && template.len() > *bl)))
        });
        if better {
            best = Some((start, end, template.len(), *kind, caps));
        }
    }
    best.map(|(start, end, _, kind, caps)| FormMatch {
        kind,
        caps,
        rest: super::scan::cut(line, start, end),
    })
}
