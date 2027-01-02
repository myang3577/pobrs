//! The seed lines of timeless jewels, which name the seed and the conqueror.

use crate::Game;

/// The seed lines of each game in lower case: the text before the seed, and the text between
/// the seed and the name of the conqueror.
#[must_use]
pub const fn timeless_seed_lines(game: Game) -> &'static [(&'static str, &'static str)] {
    match game {
        Game::Poe1 => &[
            ("bathed in the blood of ", " sacrificed in the name of "),
            (
                "carved to glorify ",
                " new faithful converted by high templar ",
            ),
            ("commanded leadership over ", " warriors under "),
            ("commissioned ", " coins to commemorate "),
            ("denoted service of ", " dekhara in the akhara of "),
            ("remembrancing ", " songworthy deeds by the line of "),
            ("subjugating ", " souls in the thrall of "),
            ("binding ", " souls to phylacteries to sustain "),
        ],
        Game::Poe2 => &[
            ("remembrancing ", " songworthy deeds by the line of "),
            ("glorifying the defilement of ", " souls in tribute to "),
        ],
    }
}

/// The seed and the conqueror name of the lower case seed line `line` of `game`.
#[must_use]
pub fn timeless_seed(game: Game, line: &str) -> Option<(u32, &str)> {
    timeless_seed_lines(game)
        .iter()
        .find_map(|(before, between)| {
            let rest = line.strip_prefix(before)?;
            let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
            let name = rest.get(digits..)?.strip_prefix(between)?;
            let seed = rest.get(..digits)?.parse().ok()?;
            (!name.is_empty()).then_some((seed, name))
        })
}

/// The name of a conqueror as the seed line shows it, for example `Doryani` for `doryani`.
#[must_use]
pub fn conqueror_display_name(name: &str) -> String {
    let mut chars = name.chars();
    chars.next().map_or_else(String::new, |first| {
        first
            .to_uppercase()
            .chain(chars.flat_map(char::to_lowercase))
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_seed_and_the_conqueror() {
        let line = "bathed in the blood of 2000 sacrificed in the name of doryani";
        assert_eq!(timeless_seed(Game::Poe1, line), Some((2000, "doryani")));
        assert_eq!(timeless_seed(Game::Poe2, line), None);
        assert_eq!(
            timeless_seed(
                Game::Poe1,
                "bathed in the blood of  sacrificed in the name of x"
            ),
            None
        );
    }
}
