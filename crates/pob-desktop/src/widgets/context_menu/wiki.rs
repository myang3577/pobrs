//! Wiki pages of items, gems, and passive nodes, as upstream `itemLib.wiki` builds them.

use pob_core::Game;
use pob_session::views::items::item_text::rarity_of;

/// The wiki page of `name`: poewiki.net for `PoE` 1 and poe2wiki.net for `PoE` 2. Spaces become
/// underscores.
#[must_use]
pub(crate) fn wiki_url(game: Game, name: &str) -> String {
    let host = match game {
        Game::Poe1 => "www.poewiki.net",
        Game::Poe2 => "www.poe2wiki.net",
    };
    format!("https://{host}/wiki/{}", name.replace(' ', "_"))
}

/// The wiki page name of the item `raw` with the base type `base_name`: the name of a unique or
/// relic, else the base type.
#[must_use]
pub(crate) fn item_page<'a>(raw: &'a str, base_name: &'a str) -> &'a str {
    if !matches!(rarity_of(raw), "UNIQUE" | "RELIC") {
        return base_name;
    }
    raw.lines()
        .map(str::trim)
        .find(|line| {
            !line.is_empty() && !line.starts_with("Item Class:") && !line.starts_with("Rarity:")
        })
        .unwrap_or(base_name)
}

/// The wiki page name of a gem: a support gem page ends with " Support".
#[must_use]
pub(crate) fn gem_page(name: &str, support: bool) -> String {
    if support && !name.ends_with(" Support") {
        format!("{name} Support")
    } else {
        name.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use pob_core::Game;

    use super::{gem_page, item_page, wiki_url};

    #[test]
    fn builds_the_page_of_each_game() {
        assert_eq!(
            wiki_url(Game::Poe1, "Doryani's Prototype"),
            "https://www.poewiki.net/wiki/Doryani's_Prototype"
        );
        assert_eq!(
            wiki_url(Game::Poe2, "Lightning Arrow"),
            "https://www.poe2wiki.net/wiki/Lightning_Arrow"
        );
    }

    #[test]
    fn names_uniques_by_title_and_other_items_by_base() {
        let unique = "Rarity: UNIQUE\nKaom's Heart\nGlorious Plate\n--------\n";
        assert_eq!(item_page(unique, "Glorious Plate"), "Kaom's Heart");
        let relic = "Item Class: Body Armours\nRarity: Relic\nTabula Rasa\nSimple Robe\n";
        assert_eq!(item_page(relic, "Simple Robe"), "Tabula Rasa");
        let rare = "Rarity: RARE\nDusk Shell\nGlorious Plate\n";
        assert_eq!(item_page(rare, "Glorious Plate"), "Glorious Plate");
    }

    #[test]
    fn names_support_gems_with_the_suffix() {
        assert_eq!(
            gem_page("Added Fire Damage", true),
            "Added Fire Damage Support"
        );
        assert_eq!(
            gem_page("Added Fire Damage Support", true),
            "Added Fire Damage Support"
        );
        assert_eq!(gem_page("Fireball", false), "Fireball");
    }
}
