//! Display formatting and UI rules for socket groups, gem rows, slots, and support links.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use pob_build::{FixedWeaponSets, GemCorruption, GroupGemStates};
use pob_core::Game;

use super::{GemView, SkillGroupView};

/// Formatted parts of one row in the list of socket groups.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SocketGroupRowDisplay {
    /// Primary label text (user label, active skill names, `<No active skills>`, or `?`).
    pub label: String,
    /// Where the group comes from or goes in, or what it uses.
    pub detail: String,
    /// Whether the group is off or socketed in the inactive `PoE` 1 weapon swap.
    pub disabled: bool,
    /// Whether this is the main socket group. A disabled main group still calculates.
    pub main: bool,
    /// Whether the group counts toward Full DPS.
    pub full_dps: bool,
    /// Colors of the enabled gems of a group of the user, as [`GemView::color`].
    pub colors: Vec<String>,
}

/// Standard `PoE` 1 `Socketed in:` slot options (`(value, display_label)`).
pub const POE1_GROUP_SLOTS: &[(&str, &str)] = &[
    ("", "None"),
    ("Weapon 1", "Weapon 1"),
    ("Weapon 2", "Weapon 2"),
    ("Weapon 1 Swap", "Weapon 1 (Swap)"),
    ("Weapon 2 Swap", "Weapon 2 (Swap)"),
    ("Helmet", "Helmet"),
    ("Body Armour", "Body Armour"),
    ("Gloves", "Gloves"),
    ("Boots", "Boots"),
    ("Amulet", "Amulet"),
    ("Ring 1", "Ring 1"),
    ("Ring 2", "Ring 2"),
    ("Ring 3", "Ring 3"),
    ("Belt", "Belt"),
];

/// Display label of a socket group (user label, enabled active skills, `<No active skills>`, or
/// `?` before evaluation).
#[must_use]
pub fn socket_group_display_label(group: &SkillGroupView, evaluated: bool) -> String {
    if let Some(label) = group.label.as_deref()
        && !label.trim().is_empty()
    {
        return label.to_owned();
    }
    if !group.active_skills.is_empty() {
        return group.active_skills.join(", ");
    }
    if evaluated {
        "<No active skills>".to_owned()
    } else {
        "?".to_owned()
    }
}

/// Whether `slot` belongs to the active weapon set in `PoE` 1.
#[must_use]
pub fn is_slot_enabled(game: Game, slot: Option<&str>, weapon_set: u32) -> bool {
    if game != Game::Poe1 {
        return true;
    }
    match slot {
        Some("Weapon 1" | "Weapon 2") => weapon_set != 2,
        Some("Weapon 1 Swap" | "Weapon 2 Swap") => weapon_set == 2,
        _ => true,
    }
}

/// The colors of the enabled gems of a group that the user made, in gem order. In `PoE` 1 they are
/// the sockets that the group needs.
fn gem_colors(group: &SkillGroupView) -> Vec<String> {
    if group.source.is_some() {
        return Vec::new();
    }
    let gems = group.gems.iter().filter(|gem| gem.enabled);
    gems.filter_map(|gem| gem.color.clone()).collect()
}

/// The gem of the main active skill of `group`, else its first active gem.
#[must_use]
pub fn main_skill_gem(group: &SkillGroupView) -> Option<&GemView> {
    let position = usize::try_from(group.main_active_skill).map_or(0, |n| n.saturating_sub(1));
    let gems = &group.active_skill_gems;
    let index = gems.get(position).or_else(|| gems.first());
    index
        .and_then(|&index| group.gems.get(index))
        .or_else(|| group.gems.iter().find(|gem| !gem.is_support))
}

/// The second line of a socket group row: the source of a granted group, the slot of a `PoE` 1
/// group, or the level and the reserved Spirit of a `PoE` 2 group.
fn group_detail(group: &SkillGroupView, game: Game) -> String {
    if let Some(granted) = &group.granted_by {
        return format!("From {}", granted.name);
    }
    if game == Game::Poe1 {
        let slot = group.slot.as_deref();
        let slots = POE1_GROUP_SLOTS
            .iter()
            .filter(|(value, _)| !value.is_empty());
        let label = slot.and_then(|slot| slots.clone().find(|(value, _)| *value == slot));
        return label
            .map(|&(_, label)| label)
            .or(slot)
            .unwrap_or("No item slot")
            .to_owned();
    }
    let level = main_skill_gem(group).and_then(|gem| gem.level);
    let level = level.map(|level| format!("Level {level}"));
    let reserved = |value: Option<f64>, unit: &str| {
        value
            .filter(|value| *value > 0.0 && group.spirit_reservation_active == Some(true))
            .map(|value| format!("{value:.0}{unit} Spirit"))
    };
    let parts = [
        level,
        reserved(group.spirit_reserved_flat, ""),
        reserved(group.spirit_reserved_percent, "%"),
    ];
    parts.into_iter().flatten().collect::<Vec<_>>().join(", ")
}

/// Formats one row of the list of socket groups.
#[must_use]
pub fn format_socket_group_row(
    group: &SkillGroupView,
    game: Game,
    evaluated: bool,
    is_main: bool,
    weapon_set: u32,
) -> SocketGroupRowDisplay {
    SocketGroupRowDisplay {
        label: socket_group_display_label(group, evaluated),
        detail: group_detail(group, game),
        disabled: !group.enabled || !is_slot_enabled(game, group.slot.as_deref(), weapon_set),
        main: is_main,
        full_dps: group.include_in_full_dps,
        colors: gem_colors(group),
    }
}

/// The links of an item, each with the colors of its sockets as [`GemView::color`], from the
/// `=` and two-space line of [`pob_build::ItemSockets`]. A socket that takes no skill gem has no
/// color.
#[must_use]
pub fn socket_links(line: &str) -> Vec<Vec<Option<&'static str>>> {
    let color = |letter: &str| match letter {
        "R" => Some("str"),
        "G" => Some("dex"),
        "B" => Some("int"),
        "W" => Some("none"),
        _ => None,
    };
    line.split_whitespace()
        .map(|link| link.split('=').map(color).collect())
        .collect()
}

/// Whether another socket group in the same `PoE` 1 equipment slot already holds an imbued support.
#[must_use]
pub fn has_imbued_elsewhere(groups: &[SkillGroupView], group_index: usize) -> bool {
    let Some(slot) = groups
        .get(group_index)
        .and_then(|group| group.slot.as_deref())
    else {
        return false;
    };
    groups.iter().enumerate().any(|(idx, other)| {
        idx != group_index && other.slot.as_deref() == Some(slot) && other.imbued_support.is_some()
    })
}

/// Whether the gem table is shown for `group` in `game`.
#[must_use]
pub fn shows_gem_table(game: Game, group: &SkillGroupView) -> bool {
    match game {
        Game::Poe1 => group.source.is_none(),
        Game::Poe2 => group.source.as_deref() != Some("Explode"),
    }
}

/// Explanatory note shown for granted or enemy-explosion socket groups, when applicable.
#[must_use]
pub fn group_source_note(
    game: Game,
    group: &SkillGroupView,
    states: Option<&GroupGemStates>,
) -> Option<String> {
    let source = group.source.as_deref()?;
    if source == "Config" {
        return None;
    }
    if source == "Explode" {
        let mut lines = vec![
            "This is a special group created for the enemy explosion effect,".to_owned(),
            "which comes from the following sources:".to_owned(),
        ];
        if let Some(states) = states {
            for name in &states.explode_sources {
                lines.push(format!("\t{name}"));
            }
        }
        lines.push(
            "You cannot delete this group, but it will disappear if you lose the above sources."
                .to_owned(),
        );
        return Some(lines.join("\n"));
    }
    if game == Game::Poe2 {
        return None;
    }
    let skill_name = group.gems.first().map_or("?", |gem| gem.name_spec.as_str());
    let granted_name = group
        .granted_by
        .as_ref()
        .map_or("?", |granted| granted.name.as_str());
    let from_node = source.starts_with("Tree:");
    let remove_action = if from_node {
        "un-allocate the node."
    } else {
        "un-equip the item."
    };
    let mut note = format!(
        "This is a special group created for the '{skill_name}' skill,\n\
         which is being provided by '{granted_name}'.\n\
         You cannot delete this group, but it will disappear if you {remove_action}"
    );
    let no_supports = states.is_some_and(|s| s.no_supports);
    if !no_supports && !from_node {
        let slot_label = group.slot.as_deref().unwrap_or(source);
        let _ = write!(
            note,
            "\n\nYou cannot add support gems to this group, but support gems in\n\
             any other group socketed into '{slot_label}'\n\
             will automatically apply to the skill."
        );
    }
    Some(note)
}

fn is_known_enabled(gem: &GemView) -> bool {
    gem.enabled && gem.err_msg.is_none()
}

/// The indices of the support gems that apply to each active gem of a group, from the effects of
/// its active skills (upstream `supportEffect.isSupporting`).
#[must_use]
pub fn supports_by_active(states: &GroupGemStates) -> HashMap<usize, HashSet<usize>> {
    let mut by_active: HashMap<usize, HashSet<usize>> = HashMap::new();
    for skill in &states.active_skills {
        let Some((first, rest)) = skill.effects.split_first() else {
            continue;
        };
        let Some(active_idx) = first.gem else {
            continue;
        };
        let entry = by_active.entry(active_idx).or_default();
        for effect in rest {
            if let Some(sup_idx) = effect.gem {
                entry.insert(sup_idx);
            }
        }
    }
    by_active
}

/// Computes the indices of other enabled gems in `gems` linked to `hovered` (supports of a hovered
/// active gem, or active gems supported by a hovered support gem).
#[must_use]
pub fn support_highlight(
    gems: &[GemView],
    states: Option<&GroupGemStates>,
    hovered: Option<usize>,
) -> HashSet<usize> {
    let (Some(states), Some(hovered)) = (states, hovered) else {
        return HashSet::new();
    };
    if !gems.get(hovered).is_some_and(is_known_enabled) {
        return HashSet::new();
    }
    let by_active = supports_by_active(states);
    let is_linked = |sup_idx: usize, act_idx: usize| -> bool {
        gems.get(sup_idx).is_some_and(|g| g.is_support)
            && gems.get(act_idx).is_some_and(|g| !g.is_support)
            && by_active
                .get(&act_idx)
                .is_some_and(|supports| supports.contains(&sup_idx))
    };
    gems.iter()
        .enumerate()
        .filter_map(|(idx, gem)| {
            (idx != hovered
                && is_known_enabled(gem)
                && (is_linked(idx, hovered) || is_linked(hovered, idx)))
            .then_some(idx)
        })
        .collect()
}

/// Whether `gem` shows its `Count:` input field.
#[must_use]
pub fn shows_gem_count(gem: &GemView) -> bool {
    !gem.is_support
        && !gem.is_granted
        && (gem.vaal_skills.is_empty() || gem.vaal_skills.iter().any(|skill| skill.enabled))
}

/// Tooltip text for the gem `Count:` field.
#[must_use]
pub const fn gem_count_tooltip(game: Game) -> &'static str {
    match game {
        Game::Poe1 => {
            "Note: `count` integer value scales the DPS of associated skill by a scalar.\n\
             To be used with totems, minions, shot-gunning of projectiles (e.g., VD, magma-orbs),\n\
             multi-hit projectiles (e.g. ball-lightning), traps, mines."
        }
        Game::Poe2 => {
            "Note: `count` numeric value scales the DPS of associated skill by a scalar.\n\
             To be used with totems, minions, shot-gunning of projectiles (e.g., VD, magma-orbs),\n\
             multi-hit projectiles (e.g. ball-lightning), traps, mines."
        }
    }
}

/// Ordered `PoE` 2 gem corruption dropdown choices (`(value, label)`).
pub const CORRUPTION_OPTIONS: &[(GemCorruption, &str)] = &[
    (GemCorruption::None, "Not Corrupted"),
    (GemCorruption::LevelUp, "+1 to Gem Level"),
    (GemCorruption::Corrupted, "Corrupted"),
    (GemCorruption::LevelDown, "-1 to Gem Level"),
];

/// Tooltip explanation when a `PoE` 2 group's weapon sets are fixed.
#[must_use]
pub const fn fixed_weapon_set_tooltip(fixed: FixedWeaponSets) -> &'static str {
    match fixed {
        FixedWeaponSets::DefaultAttack => {
            "Default attack skills can only be used in the weapon set that grants them."
        }
        FixedWeaponSets::Item => {
            "Skills granted by items in weapon slots can only be used in that item's weapon set."
        }
        FixedWeaponSets::ReservesInAllSets => {
            "This skill reserves Spirit in all weapon sets and must be enabled in all sets."
        }
    }
}

#[cfg(test)]
mod tests {
    use pob_build::{GroupGemStates, GroupSource};
    use pob_core::Game;
    use pob_core::skills::gem_state::{ActiveSkillEffects, SkillEffect};

    use super::{
        format_socket_group_row, group_source_note, has_imbued_elsewhere, is_slot_enabled,
        shows_gem_count, socket_links, support_highlight,
    };
    use crate::views::skill_views::{GemView, SkillGroupView, VaalSkillView, test_gem as gem};

    fn group_with_gems(gems: Vec<GemView>) -> SkillGroupView {
        crate::views::skill_views::test_skill_group(Some("Weapon 1"), None, gems)
    }

    #[test]
    fn formats_socket_group_row_and_swap_state() {
        let mut group = group_with_gems(vec![
            gem("Arc", "int", false),
            gem("Empower", "str", true),
            gem("Faster Attacks", "dex", true),
        ]);
        group.include_in_full_dps = true;

        assert!(is_slot_enabled(Game::Poe1, Some("Weapon 1"), 1));
        assert!(!is_slot_enabled(Game::Poe1, Some("Weapon 1"), 2));
        assert!(is_slot_enabled(Game::Poe2, Some("Weapon 1"), 2));

        let row = format_socket_group_row(&group, Game::Poe1, true, true, 2);
        assert_eq!(
            (row.label.as_str(), row.detail.as_str()),
            ("Arc", "Weapon 1")
        );
        assert!(row.disabled && row.main && row.full_dps);
        assert_eq!(row.colors, ["int", "str", "dex"]);

        group.slot = None;
        let row = format_socket_group_row(&group, Game::Poe1, true, false, 2);
        assert_eq!(row.detail, "No item slot");
        assert!(!row.disabled && !row.main);
    }

    #[test]
    fn a_poe2_row_shows_the_level_and_the_reserved_spirit() {
        let mut group = group_with_gems(vec![gem("Herald of Ice", "dex", false)]);
        let detail = |group: &SkillGroupView| {
            format_socket_group_row(group, Game::Poe2, true, false, 1).detail
        };
        assert_eq!(detail(&group), "Level 20");
        group.spirit_reserved_flat = Some(30.0);
        group.spirit_reservation_active = Some(false);
        assert_eq!(detail(&group), "Level 20");
        group.spirit_reservation_active = Some(true);
        assert_eq!(detail(&group), "Level 20, 30 Spirit");
        group.granted_by = Some(GroupSource {
            name: "Death's Oath".to_owned(),
        });
        assert_eq!(detail(&group), "From Death's Oath");
    }

    #[test]
    fn socket_links_have_the_colors_of_the_line() {
        assert_eq!(
            socket_links("R=G=B  W  A"),
            [
                vec![Some("str"), Some("dex"), Some("int")],
                vec![Some("none")],
                vec![None]
            ]
        );
        assert_eq!(socket_links(""), [] as [Vec<Option<&str>>; 0]);
    }

    #[test]
    fn checks_imbued_conflicts_source_notes_and_support_highlight() {
        let mut g1 = group_with_gems(vec![gem("Arc", "int", false), gem("Echo", "int", true)]);
        g1.imbued_support = Some("Arcane Surge".to_owned());
        let g2 = group_with_gems(vec![]);
        assert!(has_imbued_elsewhere(&[g1.clone(), g2], 1));

        let states = GroupGemStates {
            gems: Vec::new(),
            active_skills: vec![ActiveSkillEffects {
                effects: vec![
                    SkillEffect {
                        name: "Arc".to_owned(),
                        color: None,
                        gem: Some(0),
                        base_level: 20,
                        level: 20,
                        base_quality: 0,
                        quality: 0,
                    },
                    SkillEffect {
                        name: "Echo".to_owned(),
                        color: None,
                        gem: Some(1),
                        base_level: 20,
                        level: 20,
                        base_quality: 0,
                        quality: 0,
                    },
                ],
                minion: None,
            }],
            explode_sources: Vec::new(),
            no_supports: false,
            gemling_quality: false,
        };
        assert!(support_highlight(&g1.gems, Some(&states), Some(0)).contains(&1));
        assert!(support_highlight(&g1.gems, Some(&states), Some(1)).contains(&0));

        let mut granted = group_with_gems(vec![gem("Death Aura", "int", false)]);
        granted.source = Some("Item:1:Death's Oath".to_owned());
        granted.slot = Some("Body Armour".to_owned());
        granted.granted_by = Some(GroupSource {
            name: "Death's Oath".to_owned(),
        });
        let note = group_source_note(Game::Poe1, &granted, None);
        assert!(note.as_deref().is_some_and(|n| n.contains("Death's Oath")));
        assert!(group_source_note(Game::Poe2, &granted, None).is_none());

        let mut vaal = gem("Vaal Arc", "int", false);
        vaal.vaal_skills = vec![VaalSkillView {
            name: "Arc".to_owned(),
            enabled: false,
        }];
        assert!(!shows_gem_count(&vaal));
        vaal.vaal_skills[0].enabled = true;
        assert!(shows_gem_count(&vaal));
    }
}
