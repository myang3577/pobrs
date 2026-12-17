//! Path of Building stat, rarity, gem, and status colors for Hairline 4a.

use gpui::{Hsla, rgb};

/// Status color for positive indicators and tips (`--ok`).
#[must_use]
pub fn ok() -> Hsla {
    rgb(0x4c_ae_6a).into()
}

/// Status color for warnings and dirty indicators (`--warn`).
#[must_use]
pub fn warn() -> Hsla {
    rgb(0xd9_a4_41).into()
}

/// Status color for errors (`--danger`).
#[must_use]
pub fn danger() -> Hsla {
    rgb(0xd9_53_4f).into()
}

/// Color of what only one build of the Compare tab has, and of the active build there.
#[must_use]
pub fn compare_added() -> Hsla {
    rgb(0x003f_d07a).into()
}

/// Color of what the other build of the Compare tab lacks.
#[must_use]
pub fn compare_removed() -> Hsla {
    rgb(0x00f9_7316).into()
}

/// Border color for framed header pills (`--border`).
#[must_use]
pub fn border() -> Hsla {
    rgb(0x26_26_2a).into()
}

/// Background of raised bars, such as the bar of a floating overlay.
#[must_use]
pub fn panel_raised() -> Hsla {
    rgb(0x0014_1416).into()
}

/// Subtle divider between adjacent header action buttons.
#[must_use]
pub fn action_divider() -> Hsla {
    rgb(0x2a_2a_2f).into()
}

/// Text color for inactive game switcher buttons.
#[must_use]
pub fn game_inactive() -> Hsla {
    rgb(0x6f_6f_77).into()
}

/// Bright numeric stat value color in the sidebar.
#[must_use]
pub fn stat_value() -> Hsla {
    rgb(0xf5_f5_f6).into()
}

/// Stat color for negative values, over-budget point counts, and warnings (`--stat-negative`).
#[must_use]
pub fn stat_negative() -> Hsla {
    rgb(0xff_6b_6b).into()
}

/// Color for `PoE` 2 passive weapon sets (`1..=3`).
#[must_use]
pub fn weapon_set_color(set: u8) -> Hsla {
    match set {
        1 => rgb(0xe8_6a_4a).into(),
        2 => rgb(0x4a_d6_9d).into(),
        _ => rgb(0x40_a0_ff).into(),
    }
}

/// Color for gem attribute tags (`str`, `dex`, `int`).
#[must_use]
pub fn gem_color(color: Option<&str>, fallback: Hsla) -> Hsla {
    match color {
        Some("str") => rgb(0xf0_6c_5b).into(),
        Some("dex") => rgb(0x6f_d9_8a).into(),
        Some("int") => rgb(0x78_a8_ff).into(),
        _ => fallback,
    }
}

/// Resolves an upstream stat or breakdown color tone name (case-insensitive) to its Hairline 4a
/// color, returning `fallback` when the tone is absent or unrecognized.
#[must_use]
pub fn tone_color(tone: Option<&str>, fallback: Hsla) -> Hsla {
    let Some(tone) = tone else {
        return fallback;
    };
    match tone.to_ascii_lowercase().as_str() {
        "life" | "strength" => rgb(0xf0_6c_5b).into(),
        "mana" | "intelligence" => rgb(0x78_a8_ff).into(),
        "es" => rgb(0x6e_e7_f2).into(),
        "ward" => rgb(0x86_e3_cf).into(),
        "spirit" => rgb(0xf5_d0_76).into(),
        "rage" => rgb(0xf2_9d_4b).into(),
        "phys" => rgb(0xd0_d5_e0).into(),
        "fire" => rgb(0xf0_8a_4b).into(),
        "cold" => rgb(0x6b_a8_f0).into(),
        "lightning" => rgb(0xeb_d9_60).into(),
        "chaos" => rgb(0xeb_6d_b8).into(),
        "evasion" | "dexterity" => rgb(0x6f_d9_8a).into(),
        "rare" => rgb(0xf0_e6_8c).into(),
        "currency" => rgb(0xc9_bb_94).into(),
        "custom" => rgb(0x7f_e0_b8).into(),
        "magic" => rgb(0x88_88_ff).into(),
        "unique" => rgb(0xaf_60_25).into(),
        "gem" => rgb(0x1a_a2_9b).into(),
        "relic" => rgb(0x60_c0_60).into(),
        "normal" => rgb(0xc8_c8_c8).into(),
        "disabled" => rgb(0x7f_7f_7f).into(),
        "tip" => ok(),
        "negative" | "unsupported" => stat_negative(),
        "danger" => danger(),
        _ => fallback,
    }
}

#[cfg(test)]
mod tests {
    use gpui::rgb;

    use super::tone_color;

    #[test]
    fn resolves_known_tones_case_insensitively() {
        let fallback = rgb(0x11_11_11).into();
        assert_eq!(tone_color(Some("LIFE"), fallback), rgb(0xf0_6c_5b).into());
        assert_eq!(
            tone_color(Some("Strength"), fallback),
            rgb(0xf0_6c_5b).into()
        );
        assert_eq!(tone_color(Some("fire"), fallback), rgb(0xf0_8a_4b).into());
        assert_eq!(tone_color(Some("unknown"), fallback), fallback);
        assert_eq!(tone_color(None, fallback), fallback);
    }
}
