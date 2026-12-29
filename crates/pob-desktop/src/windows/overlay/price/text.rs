//! The texts of a price check.

use jiff::Timestamp;
use pob_format::localize_number;
use pob_session::import::trade::price_check::PriceItemKind;
use pob_session::views::items::clipboard::game_item::{GameItem, GameItemRarity, GameItemState};
use pob_trade::ListingNumbers;

use super::search::SearchFailure;

/// The largest number of items that a search counts.
const LARGEST_TOTAL: u64 = 10_000;

/// The line below the name of an item.
pub(super) fn subtitle(item: &GameItem) -> String {
    let rarity = match item.rarity {
        GameItemRarity::Normal => "Normal",
        GameItemRarity::Magic => "Magic",
        GameItemRarity::Rare => "Rare",
        GameItemRarity::Unique => "Unique",
        GameItemRarity::Gem => return gem_class(&item.class),
        GameItemRarity::Other => {
            return item.facts.stack_size.map_or_else(
                || item.class.clone(),
                |count| format!("Stack of {}", localize_number(&count.to_string())),
            );
        }
    };
    if item.facts.has(GameItemState::Unidentified) {
        // An item with a name has its base here.
        let text = item.title.as_ref().map_or(rarity, |_| &item.base_type);
        return format!("{text}, unidentified");
    }
    let text = item.title.as_ref().map_or(rarity, |_| &item.base_type);
    text.to_owned()
}

/// The class of a gem as a text, for example `Support gem` for `Support Gems`.
fn gem_class(class: &str) -> String {
    let class = class.trim_end_matches('s').to_lowercase();
    sentence(&class)
}

/// `text` with a capital letter at its start.
fn sentence(text: &str) -> String {
    let mut chars = text.chars();
    let first = chars.next().map(|first| first.to_uppercase().to_string());
    first.unwrap_or_default() + chars.as_str()
}

/// The number of items that a search found.
pub(super) fn found(total: u64) -> String {
    let number = localize_number(&total.min(LARGEST_TOTAL).to_string());
    let more = if total >= LARGEST_TOTAL { "+" } else { "" };
    let plural = if total == 1 { "" } else { "s" };
    format!("{number}{more} instant buyout{plural}")
}

/// `count` items named `name`, such as `3 orbs`.
pub(super) fn count(count: u32, name: &str) -> String {
    let is_orb = name.split(' ').any(|word| word == "Orb");
    let noun = if is_orb { "orb" } else { "item" };
    let plural = if count == 1 { "" } else { "s" };
    format!("{} {noun}{plural}", localize_number(&count.to_string()))
}

/// A price with the decimals that matter: a small average has more of them.
pub(super) fn amount(amount: f64) -> String {
    let decimals = match amount {
        100.0.. => 1,
        1.0.. => 2,
        0.01.. => 3,
        _ => 5,
    };
    let text = format!("{amount:.decimals$}");
    localize_number(text.trim_end_matches('0').trim_end_matches('.'))
}

/// A change of a price in percent, such as `-13% in 7 days`. `None` when the price is the same.
pub(super) fn change(percent: f64) -> Option<String> {
    let text = format!("{percent:+.0}");
    let is_same = matches!(text.as_str(), "+0" | "-0");
    (!is_same).then(|| format!("{}% in 7 days", localize_number(&text)))
}

/// A column of the listings with a number of the items: its title, the number, and its unit.
pub(super) type Column = (
    &'static str,
    fn(&ListingNumbers) -> Option<u64>,
    &'static str,
);

/// The columns that tell the listings of an item of `kind` apart.
pub(super) fn columns(kind: PriceItemKind) -> &'static [Column] {
    match kind {
        PriceItemKind::Gem => &[
            ("Level", |numbers| numbers.gem_level, ""),
            ("Quality", |numbers| numbers.quality, "%"),
        ],
        PriceItemKind::Gear | PriceItemKind::Base => {
            &[("Item level", |numbers| numbers.item_level, "")]
        }
        PriceItemKind::Named => &[
            ("Item level", |numbers| numbers.item_level, ""),
            ("Stack", |numbers| numbers.stack_size, ""),
        ],
        PriceItemKind::Unique | PriceItemKind::Map | PriceItemKind::Area => &[],
    }
}

/// The time from `listed_at`, such as `2026-12-08T22:31:05Z`, until `now`.
pub(super) fn age(listed_at: &str, now: Timestamp) -> Option<String> {
    let listed: Timestamp = listed_at.parse().ok()?;
    let minutes = (now.as_second() - listed.as_second()) / 60;
    Some(match minutes {
        ..1 => "just now".to_owned(),
        1..60 => format!("{minutes}m ago"),
        60..1440 => format!("{}h ago", minutes / 60),
        _ => format!("{}d ago", minutes / 1440),
    })
}

/// The title and the text of a wait of `seconds` for the trade site.
pub(super) fn wait(seconds: i64) -> (&'static str, String) {
    let time = match seconds {
        ..=1 => "1 second".to_owned(),
        2..120 => format!("{seconds} seconds"),
        120..7200 => format!("{} minutes", (seconds + 59) / 60),
        _ => format!("{} hours", (seconds + 3599) / 3600),
    };
    let text = format!("The trade site lets you search again in {time}.");
    ("Too many searches", text)
}

/// The title and the text of a search that found no item.
pub(super) const fn nothing_found(has_filters: bool) -> (&'static str, &'static str) {
    if has_filters {
        (
            "Nothing matches",
            "Turn off a filter or change a value, then search again.",
        )
    } else {
        (
            "Nothing found",
            "Nobody sells this for an instant buyout right now.",
        )
    }
}

/// The title and the text of a search with no answer.
pub(super) fn failure(failure: &SearchFailure) -> (&'static str, String) {
    let (title, text) = match failure {
        SearchFailure::Blocked => (
            "The trade site blocked this search",
            "Open it on the trade site instead, or try again in a few minutes.",
        ),
        SearchFailure::Login => (
            "The trade site needs a login for this search",
            "Open it on the trade site instead.",
        ),
        SearchFailure::Offline => (
            "Couldn't reach the trade site",
            "Check your connection, then search again.",
        ),
        SearchFailure::NoLeague => (
            "Couldn't find the current league",
            "Check your connection, then search again.",
        ),
        SearchFailure::NotANumber => (
            "One of the values isn't a number",
            "Fix the marked field, then search again.",
        ),
        SearchFailure::Other(error) => {
            let error = sentence(error.trim_end_matches('.'));
            return ("The search didn't work", format!("{error}."));
        }
    };
    (title, text.to_owned())
}

/// The title and the text for an item that the data of pobrs does not have.
pub(super) const NEW_ITEM: (&str, &str) = (
    "pobrs doesn't know this item yet",
    "If it's new in the game, an app update should add it soon. Until then, the price check can \
     miss some of its details.",
);

/// Tells that the search leaves out the mod lines `unknown`.
pub(super) fn unknown_mods(unknown: &[String]) -> Option<(&'static str, String)> {
    let quoted: Vec<String> = unknown.iter().map(|line| format!("\"{line}\"")).collect();
    match quoted.as_slice() {
        [] => None,
        [line] => Some((
            "pobrs doesn't know this mod yet",
            format!("{line} isn't part of the search."),
        )),
        lines => Some((
            "pobrs doesn't know these mods yet",
            format!("{} aren't part of the search.", lines.join(", ")),
        )),
    }
}

#[cfg(test)]
mod tests {
    use jiff::Timestamp;

    use super::{
        SearchFailure, age, amount, change, count, failure, found, gem_class, unknown_mods, wait,
    };

    #[test]
    fn an_age_is_short() -> Result<(), jiff::Error> {
        let now: Timestamp = "2026-12-10T12:00:00Z".parse()?;
        for (listed, expected) in [
            ("2026-12-10T11:59:30Z", "just now"),
            ("2026-12-10T11:15:00Z", "45m ago"),
            ("2026-12-10T09:30:00Z", "2h ago"),
            ("2026-12-08T22:31:05Z", "1d ago"),
        ] {
            assert_eq!(age(listed, now).as_deref(), Some(expected));
        }
        assert_eq!(age("yesterday", now), None);
        Ok(())
    }

    #[test]
    fn numbers_are_short() {
        assert_eq!(
            [amount(12.0), amount(0.5), amount(200.0)],
            ["12", "0.5", "200"]
        );
        assert_eq!([amount(203.63), amount(0.0042)], ["203.6", "0.0042"]);
        assert_eq!(change(-13.26).as_deref(), Some("-13% in 7 days"));
        assert_eq!(change(44.0).as_deref(), Some("+44% in 7 days"));
        assert_eq!(change(-0.2), None);
        assert_eq!(count(1, "Divine Orb"), "1 orb");
        assert_eq!(count(3, "Orb of Fusing"), "3 orbs");
        assert_eq!(count(20, "Scroll of Wisdom"), "20 items");
        assert_eq!(
            [found(1), found(48), found(10_000)],
            [
                "1 instant buyout",
                "48 instant buyouts",
                "10,000+ instant buyouts"
            ]
        );
        assert!(wait(42).1.ends_with("again in 42 seconds."));
        assert!(wait(290).1.ends_with("again in 5 minutes."));
        assert!(wait(20_000).1.ends_with("again in 6 hours."));
    }

    #[test]
    fn a_text_starts_with_a_capital_letter_and_has_one_period() {
        assert_eq!(gem_class("Support Gems"), "Support gem");
        let text = |error: &str| failure(&SearchFailure::Other(error.to_owned())).1;
        assert_eq!(text("Invalid query."), "Invalid query.");
        assert_eq!(text("the site is down"), "The site is down.");
    }

    #[test]
    fn unknown_mods_are_shown() {
        let lines = ["New mod".to_owned(), "Other mod".to_owned()];
        let text = |lines: &[String]| unknown_mods(lines).map(|(_, text)| text);
        assert_eq!(text(&[]), None);
        let one = text(&lines[..1]);
        assert_eq!(
            one.as_deref(),
            Some("\"New mod\" isn't part of the search.")
        );
        let two = text(&lines);
        let expected = "\"New mod\", \"Other mod\" aren't part of the search.";
        assert_eq!(two.as_deref(), Some(expected));
    }
}
