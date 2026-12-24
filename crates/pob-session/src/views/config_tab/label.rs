//! Short names of the options. The labels of upstream are questions and counts, such as "Do you
//! use Power Charges?" and "# of Power Charges (if not maximum):". A tile shows "Power Charges".

/// The options whose short name does not follow from their label.
const NAMES: &[(&str, &str)] = &[
    ("Is the enemy a Boss?", "Enemy type"),
    ("EHP calc unlucky:", "EHP unlucky hits"),
    ("Are you always moving?", "Always moving"),
    ("Is the hit an Opening Blow?", "Opening Blow"),
    ("Is the enemy near you?", "Enemy near you"),
    (
        "Is the enemy near you Linked target?",
        "Near your Linked target",
    ),
    ("Is the enemy Critically Weak", "Critically Weak"),
    ("Do you have no Runic Ward?", "No Runic Ward"),
    (
        "Do your Minions use Endur. Charges?",
        "Minion Endurance Charges",
    ),
    (
        "Have you Hit with a Proj. Att. Recently?",
        "Hit with a Projectile Attack Recently",
    ),
    (
        "Have you been hit by Light. Recently?",
        "Been hit by Lightning Recently",
    ),
    ("Enemy was Hit by Light. Damage?", "Hit by Lightning Damage"),
    (
        "Enemy hit you with Light. Damage?",
        "Enemy hit you with Lightning Damage",
    ),
];

/// The starts of a label that a name leaves out, with their replacement. The first match counts.
const STARTS: &[(&str, &str)] = &[
    ("Are you always on ", "Always on "),
    ("Are your ", ""),
    ("Are you ", ""),
    ("Do you always have ", "Always have "),
    ("Do you have a ", ""),
    ("Do you have ", ""),
    ("Do you use ", ""),
    ("Do you ", ""),
    ("Do your Minions use ", "Minion "),
    ("Do your minions have ", "Minion "),
    ("Do your ", ""),
    ("Did you ", ""),
    ("Does the enemy always have ", "Always has "),
    ("Does the enemy have ", ""),
    ("Does enemy have ", ""),
    ("Have your Minions been ", "Minions "),
    ("Have your ", ""),
    ("Have you ", ""),
    ("Have ", ""),
    ("Has your ", ""),
    ("Has a ", ""),
    ("Has ", ""),
    ("Is the enemy ", ""),
    ("Is the ", ""),
    ("Is enemy affected by ", ""),
    ("Is enemy ", ""),
    ("Is a ", ""),
    ("Is ", ""),
    ("Enemy was ", ""),
    ("How many ", ""),
    ("Number of times you've ", "Times "),
    ("# of times ", "Times "),
    ("# of ", ""),
    ("#% ", "% "),
    ("# different ", "Different "),
    ("# bolts ", "Bolts "),
];

/// The ends of a label that a name leaves out, with their replacement.
const ENDS: &[(&str, &str)] = &[
    (" (if not maximum)", ""),
    (" (if not average)", ""),
    (" (override)", ""),
    (" calculation mode", " calculation"),
    (" calc mode", " calculation"),
];

/// The name that a tile, a row, or a chip shows for an option with the upstream `label`.
#[must_use]
pub fn short_label(label: &str) -> String {
    if let Some((_, name)) = NAMES.iter().find(|(full, _)| *full == label) {
        return (*name).to_owned();
    }
    let label = label.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut name = label.trim_end_matches(['?', ':']).to_owned();
    for (end, replacement) in ENDS {
        if let Some(rest) = name.strip_suffix(end) {
            name = format!("{rest}{replacement}");
        }
    }
    if let Some((start, replacement)) = STARTS.iter().find(|(start, _)| name.starts_with(start)) {
        name = format!("{replacement}{}", &name[start.len()..]);
        // "Is Cat's Stealth active?" asks for Cat's Stealth.
        if start.starts_with("Is ")
            && let Some(rest) = name.strip_suffix(" active")
        {
            name = rest.to_owned();
        }
    }
    capitalized(&name)
}

fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map_or_default(|first| first.to_uppercase().chain(chars).collect::<String>())
}

/// The options whose label names the maximum, but whose empty field uses what the build applies.
const APPLIED: &[&str] = &["conditionShockEffect", "multiplierBleedsOnEnemy"];

/// The text of the empty number field of the option `name`, whose label says what the game uses
/// without a value: the `maximum`, if it is known, or the average.
#[must_use]
pub fn blank_text(name: &str, label: &str, maximum: Option<&str>) -> Option<String> {
    if label.contains("(if not maximum)") {
        (!APPLIED.contains(&name))
            .then(|| maximum.map_or_else(|| "Max".to_owned(), |maximum| format!("Max {maximum}")))
    } else {
        label
            .contains("(if not average)")
            .then(|| "Average".to_owned())
    }
}
