//! The socket art of a jewel, from the header lines of its item text.

use crate::art::TreeArt;

/// Cluster jewel bases. Cluster jewels always use alternate art.
const CLUSTER_SOCKET_BASES: [(&str, &str); 3] = [
    ("Medium Cluster Jewel", "JewelSocketActiveAltBlue"),
    ("Large Cluster Jewel", "JewelSocketActiveAltPurple"),
    ("Small Cluster Jewel", "JewelSocketActiveAltRed"),
];

/// Blightcore jewels (`Putrid Seed`, `Mycelium Core`) always use the art of normal sockets.
const BLIGHTCORE_SOCKET_BASES: [(&str, &str); 2] = [
    ("Mycelium Core", "JewelSocketActiveBlightcore"),
    ("Putrid Seed", "JewelSocketActiveBlightcore"),
];

/// Azmeri Charm bases, as upstream `PassiveTreeView.lua`.
const CHARM_SOCKET_BASES: [(&str, &str); 3] = [
    ("Ursine Charm", "CharmSocketActiveStr"),
    ("Corvine Charm", "CharmSocketActiveInt"),
    ("Lupine Charm", "CharmSocketActiveDex"),
];

/// Basic, Abyss, and Timeless jewel bases, as upstream `GetJewelSocketOverlay`: the base, the
/// art in a normal socket, and the art in an expansion or cluster socket.
const JEWEL_SOCKET_BASES: [(&str, &str, &str); 9] = [
    (
        "Murderous Eye Jewel",
        "JewelSocketActiveAbyss",
        "JewelSocketActiveAbyssAlt",
    ),
    (
        "Searching Eye Jewel",
        "JewelSocketActiveAbyss",
        "JewelSocketActiveAbyssAlt",
    ),
    (
        "Hypnotic Eye Jewel",
        "JewelSocketActiveAbyss",
        "JewelSocketActiveAbyssAlt",
    ),
    (
        "Ghastly Eye Jewel",
        "JewelSocketActiveAbyss",
        "JewelSocketActiveAbyssAlt",
    ),
    (
        "Prismatic Jewel",
        "JewelSocketActivePrismatic",
        "JewelSocketActivePrismaticAlt",
    ),
    (
        "Viridian Jewel",
        "JewelSocketActiveGreen",
        "JewelSocketActiveGreenAlt",
    ),
    (
        "Timeless Jewel",
        "JewelSocketActiveLegion",
        "JewelSocketActiveLegionAlt",
    ),
    (
        "Crimson Jewel",
        "JewelSocketActiveRed",
        "JewelSocketActiveRedAlt",
    ),
    (
        "Cobalt Jewel",
        "JewelSocketActiveBlue",
        "JewelSocketActiveBlueAlt",
    ),
];

/// Whether `line` starts with `prefix`, ignoring ASCII case.
fn starts_with_ignore_case(line: &str, prefix: &str) -> bool {
    line.get(..prefix.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(prefix))
}

/// An `Item Class:` or `Rarity:` line of the header.
fn is_header_meta(line: &str) -> bool {
    starts_with_ignore_case(line, "Item Class:") || starts_with_ignore_case(line, "Rarity:")
}

/// A `Name: value` line, as `Implicits: 1`: a letter, then letters and spaces, then a colon.
fn is_metadata(line: &str) -> bool {
    let mut chars = line.chars();
    if !chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic())
    {
        return false;
    }
    chars
        .find(|&next| !(next.is_ascii_alphabetic() || next == ' '))
        .is_some_and(|stop| stop == ':')
}

/// A separator line of four or more dashes, or a metadata line, ends the header.
fn ends_header(line: &str) -> bool {
    let separator = line.len() >= 4 && line.bytes().all(|byte| byte == b'-');
    separator || (is_metadata(line) && !is_header_meta(line))
}

/// The non-empty title and base lines of an item, before the first separator or metadata line.
pub(super) fn item_header_lines(text: &str) -> Vec<&str> {
    text.split('\n')
        .map(str::trim)
        .take_while(|line| !ends_header(line))
        .filter(|line| !line.is_empty() && !is_header_meta(line))
        .collect()
}

/// Whether the character is a word character of the phrase match.
fn is_word_char(char: Option<char>) -> bool {
    char.is_some_and(|char| char.is_ascii_alphanumeric())
}

/// Whether `line` holds `phrase` between non-alphanumeric characters or the line ends.
pub(super) fn contains_whole_phrase(line: &str, phrase: &str) -> bool {
    if phrase.is_empty() {
        return false;
    }
    let mut from = 0;
    while let Some(found) = line.get(from..).and_then(|rest| rest.find(phrase)) {
        let start = from + found;
        let end = start + phrase.len();
        let before = line.get(..start).and_then(|head| head.chars().next_back());
        let after = line.get(end..).and_then(|tail| tail.chars().next());
        if !is_word_char(before) && !is_word_char(after) {
            return true;
        }
        from = start
            + line
                .get(start..)
                .and_then(|tail| tail.chars().next())
                .map_or(1, char::len_utf8);
    }
    false
}

/// The value of the first base of `bases` that a line names: first a whole line, then a phrase
/// of a line.
fn match_base<T: Copy>(lines: &[&str], bases: &[(&str, T)]) -> Option<T> {
    let exact = bases
        .iter()
        .find(|(base, _)| lines.contains(base))
        .map(|&(_, value)| value);
    exact.or_else(|| {
        bases
            .iter()
            .find(|(base, _)| lines.iter().any(|line| contains_whole_phrase(line, base)))
            .map(|&(_, value)| value)
    })
}

/// Whether the jewel text describes a Blightcore jewel (`Putrid Seed`, `Mycelium Core`).
pub(super) fn is_blightcore_jewel(text: &str) -> bool {
    match_base(&item_header_lines(text), &BLIGHTCORE_SOCKET_BASES).is_some()
}

/// The `PoE` 1 socket art of the jewel in `text`, from the header lines of normal, magic, rare,
/// unique, Synthesized, Blightcore, and Charm jewels. Basic jewels in expansion or cluster
/// sockets use alternate art.
pub(super) fn poe1_jewel_socket(text: &str, use_alt_art: bool) -> Option<&'static str> {
    let lines = item_header_lines(text);
    let direct = match_base(&lines, &CLUSTER_SOCKET_BASES)
        .or_else(|| match_base(&lines, &BLIGHTCORE_SOCKET_BASES))
        .or_else(|| match_base(&lines, &CHARM_SOCKET_BASES));
    if direct.is_some() {
        return direct;
    }
    let bases = JEWEL_SOCKET_BASES.map(|(base, normal, alt)| (base, (normal, alt)));
    let (normal, alt) = match_base(&lines, &bases)?;
    Some(if use_alt_art { alt } else { normal })
}

/// The `jewelSockets` key of the jewel in `text`, as upstream picks the art of a socketed `PoE` 2
/// jewel: the art of a unique jewel by its name, else of the jewel base. Exact header lines come
/// first, then base names inside the lines, the longest key first (`Time-Lost Ruby` before
/// `Ruby`). Only trees before 1.0 have jewel art.
pub(super) fn poe2_jewel_socket<'a>(art: &'a TreeArt, text: &str) -> Option<&'a str> {
    let sockets = art.sprites.get("jewelSockets")?;
    let lines = item_header_lines(text);
    if let Some((key, _)) = lines.iter().find_map(|line| sockets.get_key_value(*line)) {
        return Some(key);
    }
    // Keys of equal length tie on their order, so the choice does not depend on the map.
    sockets
        .keys()
        .filter(|key| lines.iter().any(|line| contains_whole_phrase(line, key)))
        .max_by(|left, right| left.len().cmp(&right.len()).then_with(|| right.cmp(left)))
        .map(String::as_str)
}
