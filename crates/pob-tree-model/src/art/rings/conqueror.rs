//! The conqueror of a timeless jewel, read from its item text.

use pob_core::Game;

/// Pairs of upstream names.
type Pairs = &'static [(&'static str, &'static str)];

/// `PoE` 1 conqueror names and types, as upstream `ModParser.lua` `conquerorList` has them.
const POE1_CONQUERORS: [(&str, &str); 29] = [
    ("ahuana", "vaal"),
    ("akoya", "karui"),
    ("amanamu", "abyss_ghastly"),
    ("asenath", "maraketh"),
    ("avarius", "templar"),
    ("balbala", "maraketh"),
    ("cadiro", "eternal"),
    ("caspiro", "eternal"),
    ("chitus", "eternal"),
    ("deshret", "maraketh"),
    ("dominus", "templar"),
    ("doryani", "vaal"),
    ("kaom", "karui"),
    ("kiloava", "karui"),
    ("kurgal", "abyss_hypnotic"),
    ("maxarius", "templar"),
    ("mazcotl", "vaal"),
    ("medved", "kalguur"),
    ("nasima", "maraketh"),
    ("rakiata", "karui"),
    ("tecrod", "abyss_murderous"),
    ("uhtred", "kalguur"),
    ("ulaman", "abyss_searching"),
    ("venarius", "templar"),
    ("victario", "eternal"),
    ("vorana", "kalguur"),
    ("xibaqua", "vaal"),
    ("zerphi", "vaal"),
    ("zorath", "abyss_special"),
];

/// `PoE` 2 conqueror names and types.
const POE2_CONQUERORS: [(&str, &str); 8] = [
    ("amanamu", "abyss"),
    ("kulemak", "abyss"),
    ("kurgal", "abyss"),
    ("medved", "kalguur"),
    ("olroth", "kalguur"),
    ("tecrod", "abyss"),
    ("ulaman", "abyss"),
    ("vorana", "kalguur"),
];

/// The upstream timeless jewel lines that name the conqueror, in lower case: the text before
/// the number, and the text between the number and the name.
const POE1_LINES: [(&str, &str); 8] = [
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
];

const POE2_LINES: [(&str, &str); 2] = [
    ("remembrancing ", " songworthy deeds by the line of "),
    ("glorifying the defilement of ", " souls in tribute to "),
];

/// The name in `line` of the form `{before}{number}{between}{name}`.
fn conqueror_name<'a>(line: &'a str, (before, between): (&str, &str)) -> Option<&'a str> {
    let rest = line.strip_prefix(before)?;
    let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let name = rest.get(digits..)?.strip_prefix(between)?;
    (digits > 0 && !name.is_empty()).then_some(name)
}

/// The type of the conqueror of the timeless jewel in `text`, such as `kalguur`, as upstream
/// `jewelData.conqueredBy.conqueror.type`. `None` for a jewel without a known conqueror.
pub(super) fn conqueror_type(game: Game, text: &str) -> Option<&'static str> {
    let (lines, types): (Pairs, Pairs) = match game {
        Game::Poe1 => (&POE1_LINES, &POE1_CONQUERORS),
        Game::Poe2 => (&POE2_LINES, &POE2_CONQUERORS),
    };
    for raw in text.lines() {
        let line = raw.trim().to_lowercase();
        if let Some(name) = lines
            .iter()
            .find_map(|&pattern| conqueror_name(&line, pattern))
        {
            return types
                .iter()
                .find(|(known, _)| *known == name)
                .map(|&(_, kind)| kind);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use pob_core::Game;

    use super::conqueror_type;

    /// The item text of a timeless jewel, as the tree reads it: the title, then the item.
    fn jewel(title: &str, line: &str) -> String {
        format!(
            "{title}\nRarity: UNIQUE\n{title}\nTimeless Jewel\n--------\n{line}\nPassives in radius are Conquered by the X"
        )
    }

    #[test]
    fn reads_the_poe1_conqueror_type_of_each_timeless_jewel_line() {
        let cases = [
            (
                "Bathed in the blood of 1234 sacrificed in the name of Xibaqua",
                "vaal",
            ),
            (
                "Carved to glorify 2000 new faithful converted by High Templar Maxarius",
                "templar",
            ),
            (
                "Commanded leadership over 10000 warriors under Kaom",
                "karui",
            ),
            ("Commissioned 100000 coins to commemorate Cadiro", "eternal"),
            (
                "Denoted service of 500 dekhara in the akhara of Balbala",
                "maraketh",
            ),
            (
                "Remembrancing 300 songworthy deeds by the line of Uhtred",
                "kalguur",
            ),
            (
                "Subjugating 50 souls in the thrall of Tecrod",
                "abyss_murderous",
            ),
            (
                "Binding 40 souls to phylacteries to sustain Zorath",
                "abyss_special",
            ),
        ];
        for (line, kind) in cases {
            assert_eq!(
                conqueror_type(Game::Poe1, &jewel("Some Jewel", line)),
                Some(kind)
            );
        }
    }

    #[test]
    fn reads_the_poe2_conqueror_types() {
        let kalguur = "Remembrancing 1234 songworthy deeds by the line of Olroth";
        let abyss = "Glorifying the defilement of 4000 souls in tribute to Kulemak";
        let heroic = jewel("Heroic Tragedy", kalguur);
        assert_eq!(conqueror_type(Game::Poe2, &heroic), Some("kalguur"));
        let undying = jewel("Undying Hate", abyss);
        assert_eq!(conqueror_type(Game::Poe2, &undying), Some("abyss"));
        // `Olroth` is a `PoE` 2 conqueror only.
        assert_eq!(conqueror_type(Game::Poe1, &heroic), None);
    }

    #[test]
    fn gives_no_type_without_a_known_conqueror() {
        assert_eq!(conqueror_type(Game::Poe2, "Grand Spectrum\nRuby"), None);
        let unknown = "Remembrancing 1234 songworthy deeds by the line of Nobody";
        let text = jewel("Heroic Tragedy", unknown);
        assert_eq!(conqueror_type(Game::Poe2, &text), None);
        let no_number = "Remembrancing songworthy deeds by the line of Vorana";
        assert_eq!(conqueror_type(Game::Poe2, no_number), None);
    }
}
