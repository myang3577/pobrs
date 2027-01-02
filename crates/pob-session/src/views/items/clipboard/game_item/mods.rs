//! The mods in the text of an item. The game has two formats: the simple one marks the mods with a
//! word at the end of the line, such as `(implicit)`, and the advanced one has a line above each
//! mod, such as `{ Prefix Modifier "Stout" (Tier: 4) — Life }`, and the range of each value.

use super::facts::{GameItemState, number_after};
use super::{GameItemRarity, SEPARATOR};

/// The end of a line whose values do not scale.
const UNSCALABLE: &str = " — Unscalable Value";

/// The word that starts the line of a skill of the item (`PoE` 2).
const GRANTED_SKILL: &str = "Grants Skill: ";

/// The words at the end of a line in the simple format.
const MARKS: [(&str, GameItemModKind); 8] = [
    (" (implicit)", GameItemModKind::Implicit),
    (" (enchant)", GameItemModKind::Enchant),
    (" (rune)", GameItemModKind::Rune),
    (" (scourge)", GameItemModKind::Scourge),
    (" (crafted)", GameItemModKind::Crafted),
    (" (fractured)", GameItemModKind::Fractured),
    (" (desecrated)", GameItemModKind::Desecrated),
    (" (mutated)", GameItemModKind::Explicit),
];

/// The kind of a mod.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameItemModKind {
    /// A mod of the base, also one that a corruption gave.
    Implicit,
    /// An enchantment, also an anoint.
    Enchant,
    /// A mod of a rune or another item in a socket (`PoE` 2).
    Rune,
    /// A mod of the Scourge league (`PoE` 1).
    Scourge,
    /// An explicit mod of the crafting bench (`PoE` 1) or of another craft (`PoE` 2).
    Crafted,
    /// An explicit mod that cannot change.
    Fractured,
    /// An explicit mod of the Well of Souls (`PoE` 2).
    Desecrated,
    /// Each other explicit mod, also a mod of a unique item.
    Explicit,
}

impl GameItemModKind {
    /// Whether the mod is one of the explicit mods of the item.
    #[must_use]
    pub const fn is_explicit(self) -> bool {
        matches!(
            self,
            Self::Crafted | Self::Fractured | Self::Desecrated | Self::Explicit
        )
    }
}

/// A line of a mod.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameItemModLine {
    /// The text with the value of the item, without marks and ranges.
    pub text: String,
    /// Whether the text has the range of a value that can differ.
    pub rolls: bool,
    /// The text with the first and with the last value of each range. `None` without a range of
    /// numbers.
    pub ends: Option<[String; 2]>,
}

/// A mod, or the neighboring mods of one kind when the text does not separate them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameItemMod {
    /// The kind of the mod.
    pub kind: GameItemModKind,
    /// The tier of the mod, of which 1 is the best. Only the advanced format has it.
    pub tier: Option<u32>,
    /// The lines of the mod.
    pub lines: Vec<GameItemModLine>,
}

/// The mods in the text of an item. They are below the item level.
pub(super) fn read_mods(text: &str, rarity: GameItemRarity) -> Vec<GameItemMod> {
    let is_level = |line: &str| line.trim().starts_with("Item Level: ");
    let lines: Vec<&str> = text.lines().skip_while(|line| !is_level(line)).collect();
    let advanced = lines.iter().any(|line| line.starts_with("{ "));
    let hidden = lines
        .iter()
        .any(|line| GameItemState::of_line(line.trim()) == Some(GameItemState::Unidentified));
    let mut mods: Vec<GameItemMod> = Vec::new();
    // The text after the mods, such as the story of a unique item, looks like mods without marks.
    let mut can_be_unmarked = !advanced && !hidden && rarity != GameItemRarity::Normal;
    for section in lines.split(|line| line.trim() == SEPARATOR).skip(1) {
        let found = read_section(section, can_be_unmarked);
        if found.iter().any(|m| m.kind.is_explicit()) {
            can_be_unmarked = false;
        }
        mods.extend(found);
    }
    mods
}

/// The mods of a section. `can_be_unmarked` tells that lines without a mark can be explicit mods.
fn read_section(section: &[&str], can_be_unmarked: bool) -> Vec<GameItemMod> {
    let mut mods: Vec<GameItemMod> = Vec::new();
    // The kind of the line above the mod in the advanced format.
    let mut header = None;
    let mut marks = section.iter().filter_map(|line| read_line(line).1);
    // In the simple format, a multi-line implicit, enchant, rune, or scourge mod has its mark only
    // on its last line, and never shares a section with unmarked explicit mods.
    let non_explicit = marks.clone().find(|kind| !kind.is_explicit());
    let is_mods = section.iter().any(|line| line.starts_with("{ ")) || marks.next().is_some();
    let unmarked =
        non_explicit.or_else(|| (is_mods || can_be_unmarked).then_some(GameItemModKind::Explicit));
    for line in lines_of_mods(section) {
        if line.starts_with("{ ") {
            let kind = header_kind(line);
            header = Some(kind);
            mods.push(GameItemMod {
                kind,
                tier: number_after(line, "(Tier: "),
                lines: Vec::new(),
            });
            continue;
        }
        let (text, mark) = read_line(line);
        let of_skill = || match line.strip_prefix(GRANTED_SKILL) {
            // A skill without a level comes from the base.
            Some(skill) => skill
                .starts_with("Level ")
                .then_some(GameItemModKind::Implicit),
            None => unmarked,
        };
        let Some(kind) = mark.or(header).or_else(of_skill) else {
            continue;
        };
        match mods.last_mut() {
            Some(last) if last.kind == kind => last.lines.push(text),
            _ => mods.push(GameItemMod {
                kind,
                tier: None,
                lines: vec![text],
            }),
        }
    }
    mods.retain(|found| !found.lines.is_empty());
    mods
}

/// The lines of a section without the note, the level of a map, the states, and the help texts in
/// parentheses.
fn lines_of_mods<'a>(section: &'a [&str]) -> impl Iterator<Item = &'a str> {
    let mut help_goes_on = false;
    section.iter().map(|line| line.trim()).filter(move |line| {
        let is_help = help_goes_on || line.starts_with('(');
        help_goes_on = is_help && !line.contains(')');
        let is_mod = !line.is_empty()
            && !line.starts_with("Note: ")
            && !line.starts_with("Monster Level: ")
            && GameItemState::of_line(line).is_none();
        is_mod && !is_help
    })
}

/// The kind of the mod below a line such as `{ Implicit Modifier — Life }`.
fn header_kind(line: &str) -> GameItemModKind {
    // The name of an affix is in quotes, and can have any word.
    let title = line.split(['"', '—']).next().unwrap_or(line);
    if title.contains("Implicit") {
        GameItemModKind::Implicit
    } else if title.contains("Enhancement") {
        GameItemModKind::Enchant
    } else if title.contains("Fractured") {
        GameItemModKind::Fractured
    } else if title.contains("Desecrated") {
        GameItemModKind::Desecrated
    } else if title.contains("Crafted") {
        GameItemModKind::Crafted
    } else {
        GameItemModKind::Explicit
    }
}

/// The text of a mod line, and the kind that its marks give.
fn read_line(line: &str) -> (GameItemModLine, Option<GameItemModKind>) {
    let mut kind = None;
    let mut rest = line.trim();
    loop {
        rest = rest.strip_suffix(UNSCALABLE).unwrap_or(rest);
        let mark = MARKS
            .iter()
            .find_map(|(mark, kind)| Some((rest.strip_suffix(mark)?, *kind)));
        let Some((text, found)) = mark else {
            break;
        };
        kind = kind.or(Some(found));
        rest = text;
    }
    (without_ranges(rest), kind)
}

/// `line` without the ranges of the advanced format, such as `57(41-60)`. The game writes a range
/// directly after the value.
fn without_ranges(line: &str) -> GameItemModLine {
    let mut texts = LineTexts::default();
    let mut rest = line;
    while let Some(at) = rest.find('(') {
        let (before, range) = rest.split_at(at);
        texts.push(before);
        let is_range = before.chars().last().is_some_and(char::is_alphanumeric);
        let Some(end) = range.find(')').filter(|_| is_range) else {
            texts.push("(");
            rest = &range[1..];
            continue;
        };
        texts.add_range(&range[1..end]);
        rest = &range[end + 1..];
    }
    texts.push(rest);
    texts.into_line()
}

/// The text of a line, and its text with the ends of its ranges.
#[derive(Default)]
struct LineTexts {
    text: String,
    ends: [String; 2],
    rolls: bool,
    has_numbers: bool,
}

impl LineTexts {
    fn push(&mut self, part: &str) {
        self.text.push_str(part);
        for end in &mut self.ends {
            end.push_str(part);
        }
    }

    /// Adds the range `values` of the value at the end of the text.
    fn add_range(&mut self, values: &str) {
        if !has_two_values(values) {
            return;
        }
        self.rolls = true;
        let Some(numbers) = numbers_of(values) else {
            return;
        };
        self.has_numbers = true;
        let is_signed = numbers.iter().any(|number| number.starts_with('-'));
        for (text, number) in self.ends.iter_mut().zip(numbers) {
            replace_last_number(text, number, is_signed);
        }
    }

    fn into_line(self) -> GameItemModLine {
        // Some names have this character without a width.
        let clean = |text: String| text.replace('\u{200b}', "");
        GameItemModLine {
            text: clean(self.text),
            rolls: self.rolls,
            ends: self.has_numbers.then(|| self.ends.map(clean)),
        }
    }
}

/// The two numbers of a range such as `41-60` or `-30--10`.
fn numbers_of(range: &str) -> Option<[&str; 2]> {
    let first_digit = usize::from(range.starts_with('-'));
    let split = first_digit + range[first_digit..].find('-')?;
    let numbers = [&range[..split], &range[split + 1..]];
    let is_number = |text: &&str| text.parse::<f64>().is_ok();
    numbers.iter().all(is_number).then_some(numbers)
}

/// Replaces the number at the end of `text` with `number`. A number of a range with signs has its
/// own sign.
fn replace_last_number(text: &mut String, number: &str, is_signed: bool) {
    let mut start = text
        .trim_end_matches(|c: char| c.is_ascii_digit() || matches!(c, '.' | ','))
        .len();
    if is_signed && text[..start].ends_with(['-', '+']) {
        start -= 1;
    }
    text.truncate(start);
    text.push_str(number);
}

/// Whether a range such as `41-60`, `-30--10`, or `Amethyst-Topaz` has two different values. The
/// game writes `...` for a list of names.
fn has_two_values(range: &str) -> bool {
    if range == "..." {
        return true;
    }
    let after_sign = range.strip_prefix('-').unwrap_or(range);
    let sign = range.len() - after_sign.len();
    after_sign
        .split_once('-')
        .is_some_and(|(first, last)| range[..sign + first.len()] != *last)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ADVANCED: &str = "Item Class: Rings
Rarity: Rare
Gale Loop
Ruby Ring
--------
Item Level: 84
--------
Allocates Heavy Buffer (enchant)
--------
{ Implicit Modifier — Elemental, Fire, Resistance }
+28(20-30)% to Fire Resistance (implicit)
--------
{ Prefix Modifier \"Implicit's\" (Tier: 1) — Life }
+82(80-89) to maximum Life
(Life is what
keeps you alive)
{ Fractured Suffix Modifier \"of Skill\" (Tier: 1) — Attack  — 8% Increased }
Adds 3(2-4) to 5 Physical Damage — Unscalable Value (fractured)
40% increased Rarity of Items found
--------
Fractured Item
--------
Note: ~price 1 chaos";

    /// The kind and the lines of each mod of `text`.
    fn mods(text: &str) -> Vec<(GameItemModKind, Vec<String>)> {
        let rarity =
            if text.contains("\nRarity: Normal\n") || text.starts_with("Item Class: Viscera\n") {
                GameItemRarity::Normal
            } else {
                GameItemRarity::Rare
            };
        let mods = read_mods(text, rarity).into_iter();
        mods.map(|found| {
            let lines = found.lines.into_iter().map(|line| line.text);
            (found.kind, lines.collect())
        })
        .collect()
    }

    fn lines(lines: &[&str]) -> Vec<String> {
        lines.iter().copied().map(str::to_owned).collect()
    }

    #[test]
    fn reads_the_advanced_format() {
        assert_eq!(
            mods(ADVANCED),
            [
                (GameItemModKind::Enchant, lines(&["Allocates Heavy Buffer"])),
                (
                    GameItemModKind::Implicit,
                    lines(&["+28% to Fire Resistance"])
                ),
                (GameItemModKind::Explicit, lines(&["+82 to maximum Life"])),
                (
                    GameItemModKind::Fractured,
                    lines(&[
                        "Adds 3 to 5 Physical Damage",
                        "40% increased Rarity of Items found"
                    ])
                ),
            ]
        );
    }

    #[test]
    fn reads_the_simple_format_without_the_story() {
        let text = "Item Class: Belts\nRarity: Unique\nHeadhunter\nLeather Belt\n--------\n\
                    Item Level: 85\n--------\n+30 to maximum Life (implicit)\n--------\n\
                    +50 to Strength\n+20% to Cold Resistance (crafted)\n--------\n\
                    \"A man's soul rules from a cavern of bone\"\n- Lavianga\n--------\n\
                    Corrupted";
        assert_eq!(
            mods(text),
            [
                (GameItemModKind::Implicit, lines(&["+30 to maximum Life"])),
                (GameItemModKind::Explicit, lines(&["+50 to Strength"])),
                (
                    GameItemModKind::Crafted,
                    lines(&["+20% to Cold Resistance"])
                ),
            ]
        );
    }

    #[test]
    fn reads_a_two_line_implicit_in_the_simple_format() {
        let text = "Item Class: Tablet\nRarity: Magic\nBreeding Delirium Tablet\n--------\n\
                    Item Level: 80\n--------\nAdds a Mirror of Delirium to a Map\n\
                    10 uses remaining (implicit)\n--------\n7% increased Pack Size in Map\n\
                    --------\nCan be used in a personal Map Device to add modifiers to a Map.";
        assert_eq!(
            mods(text),
            [
                (
                    GameItemModKind::Implicit,
                    lines(&["Adds a Mirror of Delirium to a Map", "10 uses remaining"])
                ),
                (
                    GameItemModKind::Explicit,
                    lines(&["7% increased Pack Size in Map"])
                ),
            ]
        );
    }

    #[test]
    fn a_header_tells_the_kind_of_the_mod() {
        for (header, kind) in [
            (
                "{ Prefix Modifier \"Hale\" (Tier: 1) — Life }",
                GameItemModKind::Explicit,
            ),
            ("{ Unique Modifier — Life }", GameItemModKind::Explicit),
            (
                "{ Master Crafted Prefix Modifier \"Upgraded\" (Rank: 1) }",
                GameItemModKind::Crafted,
            ),
            (
                "{ Desecrated Suffix Modifier \"of Amanamu\" (Tier: 1) }",
                GameItemModKind::Desecrated,
            ),
        ] {
            assert_eq!(header_kind(header), kind, "{header}");
        }
    }

    #[test]
    fn help_texts_are_not_mods() {
        let normal = "Item Class: Flasks\nRarity: Normal\nGold Flask\n--------\nItem Level: 80\n\
                      --------\nRight click to drink.";
        assert_eq!(mods(normal), []);
        let hidden = "Item Class: Maps\nRarity: Rare\nMap (Tier 16)\n--------\nItem Level: 80\n\
                      --------\nUnidentified\n--------\nTravel to this Map.";
        assert_eq!(mods(hidden), []);
        let viscera = "Item Class: Viscera\nGreater Scorched Arm\n--------\nUpper Limb\n\
                       --------\nItem Level: 83\n--------\n\
                       Ignites you inflict deal Damage 10% Faster (implicit)\n--------\n\
                       Take this to the Wickerman in a town or hideout to attach it.";
        assert_eq!(
            mods(viscera),
            [(
                GameItemModKind::Implicit,
                lines(&["Ignites you inflict deal Damage 10% Faster"])
            )]
        );
    }

    #[test]
    fn only_a_skill_with_a_level_is_a_mod() {
        let item = |skill: &str| {
            format!(
                "Item Class: Wands\nRarity: Normal\nBone Wand\n--------\nItem Level: 80\n\
                 --------\nGrants Skill: {skill}"
            )
        };
        assert_eq!(mods(&item("Raise Shield")), []);
        assert_eq!(
            mods(&item("Level 18 Bone Blast")),
            [(
                GameItemModKind::Implicit,
                lines(&["Grants Skill: Level 18 Bone Blast"])
            )]
        );
    }

    #[test]
    fn ranges_tell_which_values_can_differ() {
        for (line, text, rolls) in [
            ("+57(41-60) to Life", "+57 to Life", true),
            ("48(50-46)% reduced", "48% reduced", true),
            ("-20(-30--10)% to Fire", "-20% to Fire", true),
            ("-20(-20--20)% to Fire", "-20% to Fire", false),
            ("Has 1(1-1) Slot", "Has 1 Slot", false),
            ("Legacy of Gold(...)", "Legacy of Gold", true),
            ("Topaz(Amethyst-Topaz) Ring", "Topaz Ring", true),
            ("Wicked Ward() can be", "Wicked Ward can be", false),
            ("Level 23 \u{200b}Despair", "Level 23 Despair", false),
            ("Two (or more) hits", "Two (or more) hits", false),
        ] {
            let found = without_ranges(line);
            assert_eq!((found.text.as_str(), found.rolls), (text, rolls), "{line}");
        }
    }

    #[test]
    fn a_range_of_numbers_has_two_ends() {
        for (line, ends) in [
            ("+57(41-60) to Life", ["+41 to Life", "+60 to Life"]),
            ("48(50-46)% reduced", ["50% reduced", "46% reduced"]),
            ("-20(-30--10)% to Fire", ["-30% to Fire", "-10% to Fire"]),
            ("+2(-5-5)% to Fire", ["-5% to Fire", "5% to Fire"]),
            ("1.25(1.1-1.3)% (max)", ["1.1% (max)", "1.3% (max)"]),
            ("Adds 5(3-6) to 9(9-9)", ["Adds 3 to 9", "Adds 6 to 9"]),
        ] {
            let ends = Some(ends.map(str::to_owned));
            assert_eq!(without_ranges(line).ends, ends, "{line}");
        }
        for line in ["Has 1(1-1) Slot", "Legacy of Gold(...)", "+5 to Life"] {
            assert_eq!(without_ranges(line).ends, None, "{line}");
        }
    }
}
