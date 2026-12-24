//! GPUI interaction tests of the Crafting page: the item header, the crafting methods, the modifier
//! pool, the history, and the way to and from the build.

mod calculator;
mod header;
mod modifiers;
mod prices;
mod simulator;
mod steps;
mod tool;
mod transfer;

use gpui::TestAppContext;
use pob_core::Game;
use pob_desktop::Page;
use pob_fixtures::DesktopFixture;
use pob_session::crafting::bench::CraftingBench;
use serde_json::{Value, json};

use crate::items::crafting::{affix, base, item_build};
use crate::items::{ItemsShell, open_items_with, write_tables};

const PREFIX: (&str, &str) = ("prefix", "explicit");
const SUFFIX: (&str, &str) = ("suffix", "explicit");

/// The family, the tag, and the side of each modifier that a ring rolls. "Life" has 2 tiers.
const MODS: [(&str, &str, (&str, &str), &str); 8] = [
    ("Life1", "life", PREFIX, "+(70-79) to maximum Life"),
    ("Life2", "life", PREFIX, "+(100-109) to maximum Life"),
    ("Mana1", "mana", PREFIX, "+(20-29) to maximum Mana"),
    ("Armour1", "armour", PREFIX, "+(30-40) to Armour"),
    ("Strength1", "attribute", SUFFIX, "+(13-17) to Strength"),
    ("Dexterity1", "attribute", SUFFIX, "+(13-17) to Dexterity"),
    ("FireRes1", "fire", SUFFIX, "+(6-11)% to Fire Resistance"),
    ("ColdRes1", "cold", SUFFIX, "+(6-11)% to Cold Resistance"),
];

/// Modifiers that only a bone gives. Each side has the 3 options of a reveal.
const DESECRATED: [(&str, &str, &str); 6] = [
    ("Abyss1", "prefix", "+(5-9) to Evasion Rating"),
    ("Abyss2", "prefix", "+(5-9) to maximum Energy Shield"),
    ("Abyss3", "prefix", "+(5-9) to Spirit"),
    ("Abyss4", "suffix", "+(5-9)% to Chaos Resistance"),
    ("Abyss5", "suffix", "+(5-9)% to Lightning Resistance"),
    ("Abyss6", "suffix", "+(5-9) to Intelligence"),
];

fn family(id: &str) -> &str {
    id.trim_end_matches(char::is_numeric)
}

fn affixes() -> Vec<Value> {
    let rolled = MODS.iter().map(|&(id, tag, side, line)| {
        let level = if id.ends_with('2') { 80 } else { 1 };
        let mut def = affix(id, side, line, family(id), level);
        def["mod_tags"] = json!([tag]);
        def
    });
    let desecrated = DESECRATED
        .iter()
        .map(|&(id, side, line)| affix(id, (side, "desecrated"), line, id, 1));
    rolled.chain(desecrated).collect()
}

fn currency(base_id: &str, name: &str, action: &str) -> Value {
    json!({
        "base_id": format!("Metadata/Items/Currency/{base_id}"),
        "name": name, "action": action, "description": name
    })
}

/// The crafting rules of `game` for [`MODS`] and [`DESECRATED`].
fn rules(game: Game) -> Value {
    let ids = MODS.iter().map(|entry| entry.0);
    let mods: serde_json::Map<_, _> = ids
        .map(|id| (id.to_owned(), json!({"families": [family(id)]})))
        .chain(DESECRATED.map(|(id, ..)| (id.to_owned(), json!({"families": [id]}))))
        .collect();
    let limits = |min, max, side| json!({"min_mods": min, "max_mods": max, "max_prefixes": side, "max_suffixes": side});
    let mut rules = json!({
        "game": game, "client_build": 1, "mods": mods, "essences": [],
        "rarities": {"magic": limits(1, 2, 1), "rare": limits(4, 6, 3)},
        "currencies": [
            currency("CurrencyRerollRare", "Chaos Orb", "reroll"),
            currency("CurrencyUpgradeToRare", "Orb of Alchemy", "transmute_to_rare"),
            currency("CurrencyAddModToRare", "Exalted Orb", "add_mod_to_rare"),
            currency("CurrencyRemoveMod", "Orb of Annulment", "remove_random_mod"),
        ],
    });
    let extra = match game {
        Game::Poe1 => json!({
            "fossils": [
                {"base_id": "Scorched", "name": "Scorched Fossil",
                 "descriptions": ["More Fire modifiers"], "tag_weights": [["fire", 1000]]},
                {"base_id": "Frigid", "name": "Frigid Fossil",
                 "descriptions": ["No Life modifiers"], "tag_weights": [["life", 0]]},
            ],
            "resonators": [
                {"base_id": "Socket1", "name": "Primitive Resonator", "sockets": 1,
                 "reforges_rare": true},
                {"base_id": "Socket2", "name": "Potent Resonator", "sockets": 2,
                 "reforges_rare": true},
            ],
        }),
        Game::Poe2 => json!({
            "omens": [{
                "base_id": "Metadata/Items/Currency/OmenOnChaosPrefix",
                "name": "Omen of Sinistral Erasure", "description": "Removes only prefixes"
            }],
            "bones": [
                {"base_id": "Bone", "name": "Preserved Collarbone", "item_classes": ["Rings"]}
            ],
        }),
    };
    if let (Some(rules), Value::Object(extra)) = (rules.as_object_mut(), extra) {
        rules.extend(extra);
    }
    rules
}

/// Writes game data and crafting rules of `game`. The other game has no crafting rules.
fn write_rules(fixture: &DesktopFixture, game: Game) -> std::path::PathBuf {
    let tables =
        json!({ "bases": [base("Steel Ring", "Ring", "ring")], "item_affixes": affixes() });
    let dir = write_tables(fixture, game, tables);
    let trade = json!({
        "game": game, "upstream_commit": "test", "query_mods": {}, "pseudo_stats": [],
        "currency_names": {},
    });
    for (name, text) in [("crafting", rules(game)), ("trade", trade)] {
        let written = std::fs::write(dir.join(format!("{name}-{game}.json")), text.to_string());
        assert!(written.is_ok(), "write the {name} data");
    }
    dir
}

/// A build with a rare ring, whose last line no crafting rule knows, and a unique ring.
fn build(game: Game) -> String {
    let rare = "Rarity: RARE\nDoom Bite\nSteel Ring\nItem Level: 84\nImplicits: 0\n\
        +75 to maximum Life\n+15 to Strength\n+8 to Accuracy Rating";
    let unique = "Rarity: UNIQUE\nRing of Tests\nSteel Ring\nImplicits: 0\n+10 to Strength";
    item_build(game, "Ring 1", rare).replace(
        "<ItemSet",
        &format!("<Item id=\"2\">{unique}</Item>\n    <ItemSet"),
    )
}

/// Opens the Crafting page of [`build`], whose rare ring has one modifier more on its suffix side
/// than the limit.
fn open_full_ring<'a>(label: &str, cx: &'a mut TestAppContext) -> Option<ItemsShell<'a>> {
    let game = Game::Poe1;
    let more = "+15 to Strength\n+15 to Dexterity\n+8% to Fire Resistance\n+8% to Cold Resistance";
    let xml = build(game).replacen("+15 to Strength", more, 1);
    let mut shell = open_items_with(label, &xml, |fixture| write_rules(fixture, game), cx)?;
    shell.click("rail-item-crafting");
    shell.click("craft-start-build");
    shell.keys("enter");
    Some(shell)
}

/// Opens [`build`] on the Gear page, with the crafting rules of `game`.
fn open_gear<'a>(label: &str, game: Game, cx: &'a mut TestAppContext) -> Option<ItemsShell<'a>> {
    open_items_with(
        label,
        &build(game),
        |fixture| write_rules(fixture, game),
        cx,
    )
}

/// Opens the Crafting page without an item.
fn open_craft<'a>(label: &str, game: Game, cx: &'a mut TestAppContext) -> Option<ItemsShell<'a>> {
    let mut shell = open_gear(label, game, cx)?;
    shell.click("rail-item-crafting");
    Some(shell)
}

/// Opens the Crafting page with a normal Steel Ring.
fn open_ring<'a>(label: &str, game: Game, cx: &'a mut TestAppContext) -> Option<ItemsShell<'a>> {
    let mut shell = open_craft(label, game, cx)?;
    shell.click("craft-start-base");
    shell.keys("s t e e l enter");
    Some(shell)
}

impl ItemsShell<'_> {
    /// Reads the bench of the Crafting page. The test fails without an item on it.
    fn bench<T: Default>(&mut self, read: impl FnOnce(&CraftingBench) -> T) -> T {
        self.cx.run_until_parked();
        let value = self.app.read_with(self.cx, |app, cx| {
            app.craft_tab().read(cx).bench(cx).map(read)
        });
        assert!(value.is_some(), "the Crafting page has an item");
        value.unwrap_or_default()
    }

    /// The names of the modifiers of the item on the Crafting page.
    fn craft_mods(&mut self) -> Vec<String> {
        self.bench(|bench| bench.mods().into_iter().map(|row| row.name).collect())
    }

    /// The names of the steps, and whether each is undone.
    fn craft_steps(&mut self) -> Vec<(String, bool)> {
        self.bench(|bench| {
            let rows = bench.history().into_iter();
            rows.map(|row| (row.name, row.undone)).collect()
        })
    }

    /// Whether the element with `selector` is painted.
    fn paints(&mut self, selector: &'static str) -> bool {
        self.cx.run_until_parked();
        let _ = self.cx.refresh();
        self.cx.debug_bounds(selector).is_some()
    }

    fn active_page(&mut self) -> Option<Page> {
        self.app.read_with(self.cx, |app, _| app.active_page())
    }
}
