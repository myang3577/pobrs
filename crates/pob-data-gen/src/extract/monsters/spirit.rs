//! Spirit that a `PoE` 2 monster reserves (`Export/Scripts/minions.lua`).

/// Spirit that a monster with `experience` percent of the base experience reserves as a spectre.
///
/// `Bind Spectre` reserves 35% less at 100% experience and no less from 180%. The reduction is a
/// whole percent.
pub(super) fn spirit_reservation(experience: f64, is_spectre: bool) -> f64 {
    let reservation = (experience / 100.0).powf(0.75) * 50.0;
    let reduction = if is_spectre {
        (35.0 * ((180.0 - experience) / 80.0).clamp(0.0, 1.0)).floor()
    } else {
        0.0
    };
    (reservation * (1.0 - reduction / 100.0)).floor()
}

#[cfg(test)]
mod tests {
    use super::spirit_reservation;

    /// `Bind Spectre` reserves 35% less at 100% experience and no less from 180%.
    #[test]
    fn a_spectre_reserves_less_spirit_up_to_180_percent_experience() {
        for (experience, spectre, other) in [
            (100.0, 32.0, 50.0),
            (140.0, 53.0, 64.0),
            (180.0, 77.0, 77.0),
            (300.0, 113.0, 113.0),
        ] {
            assert_eq!(spirit_reservation(experience, true), spectre);
            assert_eq!(spirit_reservation(experience, false), other);
        }
    }
}
