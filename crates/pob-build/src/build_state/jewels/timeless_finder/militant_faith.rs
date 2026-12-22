//! The Militant Faith item made by `TimelessJewelListControl:OnSelClick`.

use std::fmt::Write;

use pob_poe1::calc::TimelessJewelKind;

use crate::BuildError;

/// Saved positions of `devotionVariants` mapped to their IDs.
const DEVOTION_IDS: [u8; 17] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 17, 15, 16];
const ANY: u8 = 1;
const FIRST_MOD: u8 = 2;
const MOD_COUNT: u8 = 16;

const CONQUERORS: [(&str, &str); 3] = [
    ("Avarius", "Power of Purpose"),
    ("Dominus", "Inner Conviction"),
    ("Maxarius", "Transcendence"),
];

const MOD_NAMES: &str = "Variant: Totem Damage
Variant: Brand Damage
Variant: Channelling Damage
Variant: Area Damage
Variant: Elemental Damage
Variant: Elemental Resistances
Variant: Effect of non-Damaging Ailments
Variant: Elemental Ailment Duration
Variant: Duration of Curses
Variant: Minion Attack and Cast Speed
Variant: Minions Accuracy Rating
Variant: Mana Regen
Variant: Mana Cost (legacy)
Variant: Non-Curse Aura Effect
Variant: Defences from Shield
Variant: Mana Cost Efficiency
";
const MOD_LINES: &str = "{variant:4}4% increased Totem Damage per 10 Devotion
{variant:5}4% increased Brand Damage per 10 Devotion
{variant:6}Channelling Skills deal 4% increased Damage per 10 Devotion
{variant:7}4% increased Area Damage per 10 Devotion
{variant:8}4% increased Elemental Damage per 10 Devotion
{variant:9}+2% to all Elemental Resistances per 10 Devotion
{variant:10}3% increased Effect of non-Damaging Ailments on Enemies per 10 Devotion
{variant:11}4% reduced Elemental Ailment Duration on you per 10 Devotion
{variant:12}4% reduced Duration of Curses on you per 10 Devotion
{variant:13}1% increased Minion Attack and Cast Speed per 10 Devotion
{variant:14}Minions have +60 to Accuracy Rating per 10 Devotion
{variant:15}Regenerate 0.6 Mana per Second per 10 Devotion
{variant:16}1% reduced Mana Cost of Skills per 10 Devotion
{variant:17}1% increased effect of Non-Curse Auras per 10 Devotion
{variant:18}3% increased Defences from Equipped Shield per 10 Devotion
{variant:19}3% increased Mana Cost Efficiency per 10 Devotion";

fn resolve_variants(
    positions: [u32; 2],
    mut roll: impl FnMut() -> Result<u8, BuildError>,
) -> Result<[u8; 2], BuildError> {
    let mut ids = [ANY; 2];
    for (id, position) in ids.iter_mut().zip(positions) {
        let index = usize::try_from(position)
            .ok()
            .and_then(|index| index.checked_sub(1));
        *id = match index.and_then(|index| DEVOTION_IDS.get(index)).copied() {
            Some(ANY) => roll()?,
            Some(id) => id,
            None => {
                return Err(BuildError::InvalidInput(format!(
                    "invalid Devotion variant {position}"
                )));
            }
        };
    }
    if ids[0] == ids[1] {
        ids[0] = ids[0] % MOD_COUNT + FIRST_MOD;
    }
    Ok(ids)
}

fn roll_variant() -> Result<u8, BuildError> {
    let mut byte = [0];
    getrandom::fill(&mut byte).map_err(|error| {
        BuildError::InvalidInput(format!("could not roll a Devotion variant: {error}"))
    })?;
    Ok(byte[0] % MOD_COUNT + FIRST_MOD)
}

pub(super) fn item_text(
    kind: &TimelessJewelKind,
    seed: u32,
    conqueror: &str,
    positions: [u32; 2],
) -> Result<String, BuildError> {
    let [first, second] = resolve_variants(positions, roll_variant)?;
    let selected = CONQUERORS
        .iter()
        .position(|(name, _)| name.eq_ignore_ascii_case(conqueror.trim()));
    let selected_variant = selected.map_or(1, |index| index + 1);
    let mut text = String::from(
        "Rarity: UNIQUE\nMilitant Faith\nTimeless Jewel\nLeague: Legion\nLimited to: 1 Historic\nHas Alt Variant: true\nHas Alt Variant Two: true\n",
    );
    let mut seeds = String::new();
    for (index, &(name, keystone)) in CONQUERORS.iter().enumerate() {
        // Builds can still use the legacy conqueror, which takes the first variant in this case.
        let (name, keystone) = if selected.is_none() && index == 0 {
            ("Venarius", "The Agnostic")
        } else {
            (name, keystone)
        };
        let _ = writeln!(text, "Variant: {name} ({keystone})");
        let _ = writeln!(
            seeds,
            "{{variant:{}}}{}",
            index + 1,
            kind.seed_line(seed, name)
        );
    }
    let _ = write!(
        text,
        "{MOD_NAMES}Selected Variant: {selected_variant}\nSelected Alt Variant: {}\nSelected Alt Variant Two: {}\nRadius: Large\nImplicits: 0\n{seeds}{MOD_LINES}\nPassives in radius are Conquered by the Templars\nHistoric",
        first + 2,
        second + 2,
    );
    Ok(text)
}

#[cfg(test)]
mod tests {
    use pob_poe1::item::ParsedItem;

    use super::*;
    use crate::build_state::jewels::timeless_finder::ApplyTimelessSeedRequest;
    use crate::build_state::jewels::timeless_finder::tests::{TestResult, finder_state};

    #[test]
    fn applied_seed_has_both_selected_devotion_modifiers() -> TestResult {
        let (mut state, _tables) = finder_state("faith-mods")?;
        for socket_jewel in [false, true] {
            let applied = state.apply_timeless_seed(&ApplyTimelessSeedRequest {
                jewel_type: 4,
                socket_node_id: 10,
                seed: 5469,
                conqueror: "Dominus".to_owned(),
                socket_jewel,
                devotion_variants: [16, 3],
            })?;
            assert_eq!(applied.socketed, socket_jewel);
            let raw = state
                .active_build_ref()?
                .items
                .last()
                .ok_or("missing jewel")?;
            let parser = state
                .game_data(pob_core::Game::Poe1)
                .ok_or("missing game data")?
                .poe1_parser()?;
            let item = ParsedItem::parse(&raw.text, parser);
            assert_eq!(
                item.explicit_mods
                    .iter()
                    .filter(|line| item.mod_line_active(&line.tags))
                    .map(|line| line.text.as_str())
                    .collect::<Vec<_>>(),
                [
                    "Carved to glorify 5469 new faithful converted by High Templar Dominus",
                    "4% increased Brand Damage per 10 Devotion",
                    "1% increased effect of Non-Curse Auras per 10 Devotion",
                    "Passives in radius are Conquered by the Templars",
                    "Historic",
                ]
            );
        }
        Ok(())
    }

    #[test]
    fn any_rolls_each_slot_and_duplicate_rolls_change_the_first() -> Result<(), BuildError> {
        let mut rolls = [2, 17].into_iter();
        let mut roll = || {
            rolls
                .next()
                .ok_or_else(|| BuildError::InvalidInput("unexpected roll".to_owned()))
        };
        assert_eq!(resolve_variants([1, 1], &mut roll)?, [2, 17]);
        assert_eq!(resolve_variants([15, 1], || Ok(17))?, [3, 17]);
        assert_eq!(resolve_variants([3, 3], &mut roll)?, [5, 3]);
        Ok(())
    }
}
