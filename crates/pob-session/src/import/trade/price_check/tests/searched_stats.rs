//! Tests for [`PriceCheck::searches_for`]: plain mods, pseudo totals, mod domains, and disabled
//! filters across both games.

use pob_core::Game;

use super::{PriceCheck, TestResult, check_text, check_with};

/// Turns on only the filter with `text`, and fails if the price check does not have it.
fn enable_only(check: &mut PriceCheck, text: &str) -> Result<(), &'static str> {
    let mut found = false;
    for filter in &mut check.filters {
        let matches = filter.text == text;
        filter.on = matches;
        found |= matches;
    }
    if found { Ok(()) } else { Err("missing filter") }
}

#[test]
fn marks_plain_mod_stats_and_respects_mod_domains_for_both_games() -> TestResult {
    for game in [Game::Poe1, Game::Poe2] {
        let item = "Item Class: Jewels\nRarity: Rare\nGale Eye\nCobalt Jewel\n--------\n\
                    Item Level: 80\n--------\n8% increased Attack Speed\n10% increased Cast Speed";
        let mut check = check_text(game, item)?;
        enable_only(&mut check, "8% increased Attack Speed")?;
        // `stat_210067635` is `% increased Attack Speed`;
        // `stat_2891184298` is `% increased Cast Speed`.
        assert!(check.searches_for("explicit.stat_210067635"), "{game}");
        assert!(check.searches_for("fractured.stat_210067635"), "{game}");
        assert!(check.searches_for("mutated.stat_210067635"), "{game}");
        assert_eq!(
            check.searches_for("crafted.stat_210067635"),
            game == Game::Poe2,
            "{game}"
        );
        assert_eq!(
            check.searches_for("desecrated.stat_210067635"),
            game == Game::Poe2,
            "{game}"
        );
        assert!(!check.searches_for("implicit.stat_210067635"), "{game}");
        assert!(!check.searches_for("rune.stat_210067635"), "{game}");
        // Cast speed filter is off, so it must not be marked.
        assert!(!check.searches_for("explicit.stat_2891184298"), "{game}");
    }
    Ok(())
}

#[test]
fn fractured_base_filter_matches_only_fractured_mods() -> TestResult {
    for game in [Game::Poe1, Game::Poe2] {
        let text = "Item Class: Rings\nRarity: Rare\nGale Loop\nRuby Ring\n--------\n\
                    Item Level: 85\n--------\n+93 to maximum Life (fractured)";
        let mut base = check_with(game, text, PriceCheck::of_base)?.ok_or("no base check")?;
        enable_only(&mut base, "+93 to maximum Life")?;
        assert!(base.searches_for("fractured.stat_3299347043"), "{game}");
        assert!(!base.searches_for("explicit.stat_3299347043"), "{game}");
    }
    Ok(())
}

#[test]
fn marks_all_parts_of_enabled_totals_and_nothing_when_off() -> TestResult {
    let text = "Item Class: Rings\nRarity: Rare\nSol Grip\nRuby Ring\n--------\n\
                Item Level: 85\n--------\n+25% to Fire Resistance (implicit)\n--------\n\
                +93 to maximum Life\n+41 to Strength\n+30% to Cold Resistance";
    for game in [Game::Poe1, Game::Poe2] {
        let mut ring = check_text(game, text)?;
        enable_only(&mut ring, "Total life")?;
        // Life, Strength, and All Attributes all contribute to Total life across mod domains.
        assert!(ring.searches_for("explicit.stat_3299347043"), "{game}");
        assert!(ring.searches_for("implicit.stat_3299347043"), "{game}");
        assert!(ring.searches_for("desecrated.stat_3299347043"), "{game}");
        assert!(ring.searches_for("explicit.stat_4080418644"), "{game}");
        assert!(ring.searches_for("explicit.stat_1379411836"), "{game}");
        // Fire Resistance and Mana are not part of Total life.
        assert!(!ring.searches_for("explicit.stat_3372524247"), "{game}");
        assert!(!ring.searches_for("explicit.stat_1050105434"), "{game}");

        // Turning on Total elemental resistance marks single, dual, and all-res stats.
        enable_only(&mut ring, "Total elemental resistance")?;
        assert!(ring.searches_for("explicit.stat_3372524247"), "{game}");
        assert!(ring.searches_for("implicit.stat_3441501978"), "{game}");
        assert!(ring.searches_for("explicit.stat_2901986750"), "{game}");
        assert!(!ring.searches_for("explicit.stat_3299347043"), "{game}");

        // Turning every filter off marks nothing.
        for filter in &mut ring.filters {
            filter.on = false;
        }
        assert!(!ring.searches_for("explicit.stat_3299347043"), "{game}");
        assert!(!ring.searches_for("explicit.stat_3372524247"), "{game}");
        assert!(!ring.searches_for("explicit.stat_4080418644"), "{game}");
    }
    Ok(())
}

#[test]
fn marks_attribute_and_chaos_resistance_totals_for_both_games() -> TestResult {
    for game in [Game::Poe1, Game::Poe2] {
        let ring = "Item Class: Rings\nRarity: Rare\nDoom Band\nAmethyst Ring\n--------\n\
                    Item Level: 80\n--------\n+20% to Chaos Resistance\n+30 to Dexterity";
        let mut check = check_text(game, ring)?;
        enable_only(&mut check, "Total chaos resistance")?;
        // Chaos resistance and Fire+Chaos resistance are both parts of Total chaos resistance.
        assert!(check.searches_for("explicit.stat_2923486259"), "{game}");
        assert!(check.searches_for("explicit.stat_378817135"), "{game}");
        assert!(!check.searches_for("explicit.stat_3261801346"), "{game}");

        enable_only(&mut check, "Total dexterity")?;
        // Dexterity, Strength+Dexterity, and All Attributes are parts of Total dexterity.
        assert!(check.searches_for("explicit.stat_3261801346"), "{game}");
        assert!(check.searches_for("explicit.stat_538848803"), "{game}");
        assert!(check.searches_for("explicit.stat_1379411836"), "{game}");
        assert!(!check.searches_for("explicit.stat_2923486259"), "{game}");
    }
    Ok(())
}
