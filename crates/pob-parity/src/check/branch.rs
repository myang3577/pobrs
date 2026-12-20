//! What the current branch changes since it left `origin/main`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::process::Command;

use pob_data_gen::extract::pins::{ExtractedTable, PINS_PATH, Pin, parse_pins};

use super::LEDGER;

pub(super) type Pins = BTreeMap<String, Pin>;

/// The current pins, and the state of the commit at which the branch left `origin/main`.
#[derive(Debug)]
pub(super) struct Branch {
    pub(super) pins: Pins,
    base_pins: Pins,
    base_ledger: BTreeSet<String>,
}

impl Branch {
    /// Reads the branch of a checkout. It uses the local `origin/main`, without the network.
    pub(super) fn read(repository: &Path) -> Result<Self, String> {
        let path = repository.join(PINS_PATH);
        let pins = fs::read_to_string(&path)
            .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
        let base = git(repository, &["merge-base", "origin/main", "HEAD"])?;
        let base = base.trim();
        let base_pins = git(repository, &["show", &format!("{base}:{PINS_PATH}")])?;
        // Every ID starts with the game, so the lines with a reason do not match.
        #[rustfmt::skip]
        let base_ledger = git(repository, &[
            "grep", "--no-color", "--no-line-number", "--no-column", "-h", "-e", "^poe", base, "--", LEDGER,
        ])?;
        Ok(Self {
            pins: parse_pins(&pins)?,
            base_pins: parse_pins(&base_pins)?,
            base_ledger: base_ledger.lines().map(str::to_owned).collect(),
        })
    }

    /// Returns entries added by the branch and the subset that the pins do not permit.
    pub(super) fn additions(
        &self,
        ledger: &BTreeSet<String>,
    ) -> (BTreeSet<String>, BTreeSet<String>) {
        let added: BTreeSet<String> = ledger.difference(&self.base_ledger).cloned().collect();
        let commits = |pins: &Pins| {
            pins.iter()
                .map(|(section, pin)| (section.clone(), pin.commit.clone()))
                .collect::<BTreeMap<_, _>>()
        };
        let disallowed = if commits(&self.pins) == commits(&self.base_pins) {
            added
                .iter()
                .filter(|id| !self.extraction_changed(id))
                .cloned()
                .collect()
        } else {
            BTreeSet::new()
        };
        (added, disallowed)
    }

    fn extraction_changed(&self, id: &str) -> bool {
        let Some((game, case)) = id.split_once('/') else {
            return false;
        };
        let Some((kind, name)) = case.split_once('/') else {
            return false;
        };
        let tables: &[ExtractedTable] = match kind {
            "bases" => &[ExtractedTable::Bases],
            "mods" => &[
                ExtractedTable::Mods,
                ExtractedTable::Essence,
                ExtractedTable::LiquidEmotions,
                ExtractedTable::Enchantments,
                ExtractedTable::ClusterJewels,
                ExtractedTable::Crucible,
                ExtractedTable::Tattoos,
            ],
            "skills" => &[
                ExtractedTable::Costs,
                ExtractedTable::Skills,
                ExtractedTable::Minions,
            ],
            "config" => &[ExtractedTable::BossSkills],
            "uniques" => &[ExtractedTable::FlavourText],
            // The variations of granted skills and of skill gems run the skills of the table.
            "variations" if name.starts_with("granted/") || name.starts_with("skills/") => {
                &[ExtractedTable::Skills]
            }
            _ => return false,
        };
        let source = |pins: &Pins, table| pins.get(game).and_then(|pin| pin.extracted_build(table));
        !name.is_empty()
            && tables
                .iter()
                .any(|&table| source(&self.pins, table) != source(&self.base_pins, table))
    }
}

/// Runs Git and returns its output.
fn git(repository: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(repository)
        .args(args)
        .output()
        .map_err(|err| format!("failed to run git: {err}"))?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    // `git grep` fails without a message when no line matches.
    let no_match = args[0] == "grep" && stderr.is_empty();
    if !output.status.success() && !no_match {
        return Err(format!("git {} failed: {}", args.join(" "), stderr.trim()));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracted_mods_only_allow_mod_cases_of_that_game() -> Result<(), String> {
        let base = "[poe2]\ncommit = 'c'\nclient_build = 334416\nextracted_tables = ['bases']";
        let branch = Branch {
            pins: parse_pins(&base.replace("['bases']", "['bases', 'mods']"))?,
            base_pins: parse_pins(base)?,
            base_ledger: BTreeSet::new(),
        };
        let mods = "poe2/mods/Added Life";
        let bases = "poe2/bases/Iron Ring";
        let other_game = "poe1/mods/Added Life";
        let skill = "poe2/skills/Frost Bomb";
        let ledger = BTreeSet::from([mods, bases, other_game, skill].map(str::to_owned));
        let (added, denied) = branch.additions(&ledger);

        assert_eq!(added, ledger);
        assert_eq!(
            denied,
            BTreeSet::from([bases, other_game, skill].map(str::to_owned))
        );
        Ok(())
    }

    #[test]
    fn data_file_tables_allow_no_matrix_cases() -> Result<(), String> {
        let base = "[poe2]\ncommit = 'c'\nclient_build = 334416\nextracted_tables = ['bases']";
        let branch = Branch {
            pins: parse_pins(&base.replace("['bases']", "['bases', 'misc', 'runes']"))?,
            base_pins: parse_pins(base)?,
            base_ledger: BTreeSet::new(),
        };
        let ledger =
            BTreeSet::from(["poe2/skills/Frost Bomb", "poe2/items/Desert Rune"].map(str::to_owned));
        let (_, denied) = branch.additions(&ledger);

        assert_eq!(denied, ledger);
        Ok(())
    }

    #[test]
    fn extracted_jewel_tables_allow_mod_cases_of_that_game() -> Result<(), String> {
        let base =
            "[poe1]\ncommit = 'c'\nclient_build = 333804\nextracted_tables = ['bases', 'mods']";
        for table in ["enchantments", "cluster_jewels", "crucible", "tattoos"] {
            let branch = Branch {
                pins: parse_pins(&base.replace(
                    "['bases', 'mods']",
                    &format!("['bases', 'mods', '{table}']"),
                ))?,
                base_pins: parse_pins(base)?,
                base_ledger: BTreeSet::new(),
            };
            let mods = "poe1/mods/Added Life";
            let bases = "poe1/bases/Iron Ring";
            let other_game = "poe2/mods/Added Life";
            let ledger = BTreeSet::from([mods, bases, other_game].map(str::to_owned));
            let (_, denied) = branch.additions(&ledger);
            assert_eq!(
                denied,
                BTreeSet::from([bases, other_game].map(str::to_owned)),
                "{table}"
            );
        }
        Ok(())
    }

    /// The ledger additions that the pin change from `base` to `next` denies, of the allowed
    /// and the denied cases.
    fn denied_additions(
        [base, next]: [&str; 2],
        allowed: &[&str],
        denied: &[&str],
    ) -> Result<BTreeSet<String>, String> {
        let branch = Branch {
            pins: parse_pins(next)?,
            base_pins: parse_pins(base)?,
            base_ledger: BTreeSet::new(),
        };
        let ledger: BTreeSet<String> = allowed
            .iter()
            .chain(denied)
            .map(|&case| case.to_owned())
            .collect();
        Ok(branch.additions(&ledger).1)
    }

    fn cases(cases: &[&str]) -> BTreeSet<String> {
        cases.iter().map(|&case| case.to_owned()).collect()
    }

    #[test]
    fn extracted_small_tables_scope_allowed_matrix_kinds() -> Result<(), String> {
        let base =
            "[poe2]\ncommit = 'c'\nclient_build = 334416\nextracted_tables = ['bases', 'mods']";
        let next = "[poe2]\ncommit = 'c'\nclient_build = 334416\nextracted_tables = \
            ['bases', 'mods', 'costs', 'flavour_text', 'essence', 'liquid_emotions']";
        let allowed = [
            "poe2/skills/Frost Bomb",
            "poe2/uniques/Bramblejack",
            "poe2/mods/Added Life",
        ];
        let denied = [
            "poe2/bases/Iron Ring",
            "poe2/tree/Chaos Inoculation",
            "poe1/skills/Fireball",
        ];
        assert_eq!(
            denied_additions([base, next], &allowed, &denied)?,
            cases(&denied)
        );
        Ok(())
    }

    #[test]
    fn extracted_skills_allow_skill_cases_of_that_game() -> Result<(), String> {
        let base = "[poe1]\ncommit = 'c'\nclient_build = 333804\nextracted_tables = ['bases']";
        let next =
            "[poe1]\ncommit = 'c'\nclient_build = 333804\nextracted_tables = ['bases', 'skills']";
        let allowed = [
            "poe1/skills/Fireball",
            "poe1/variations/granted/bases/Offering Wand/Exsanguinate",
            "poe1/variations/skills/B-iYfZBN_50L/base",
        ];
        let denied = [
            "poe1/mods/Added Life",
            "poe1/variations/config/B-iYfZBN_50L/base",
            "poe2/skills/Frost Bomb",
        ];
        assert_eq!(
            denied_additions([base, next], &allowed, &denied)?,
            cases(&denied)
        );
        Ok(())
    }

    #[test]
    fn extracted_minions_and_boss_skills_scope_allowed_matrix_kinds() -> Result<(), String> {
        let base = "[poe1]\ncommit = 'c'\nclient_build = 333804\nextracted_tables = ['bases']";
        let next = "[poe1]\ncommit = 'c'\nclient_build = 333804\nextracted_tables = \
            ['bases', 'minions', 'boss_skills']";
        let allowed = [
            "poe1/skills/Raise Zombie",
            "poe1/config/presetBossSkills=Shaper Slam",
        ];
        let denied = ["poe1/mods/Added Life", "poe2/skills/Raise Zombie"];
        assert_eq!(
            denied_additions([base, next], &allowed, &denied)?,
            cases(&denied)
        );
        Ok(())
    }
}
