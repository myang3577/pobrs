//! What the current branch changes since it left `origin/main`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::process::Command;

use pob_data_gen::extract::pins::{ExtractedTable, PINS_PATH, Pin, parse_pins};

use super::LEDGER;
use crate::ledger::Entries;

pub(super) type Pins = BTreeMap<String, Pin>;

/// The current pins, and the state of the commit at which the branch left `origin/main`.
#[derive(Debug)]
pub(super) struct Branch {
    pub(super) pins: Pins,
    base_pins: Pins,
    base_ledger: BTreeSet<String>,
}

/// Ledger entries that a branch adds.
#[derive(Debug, Default)]
pub(super) struct Additions {
    /// Every entry that `origin/main` does not have.
    pub(super) added: BTreeSet<String>,
    /// The added entries with a client data reason, with the output keys that they excuse.
    pub(super) client_data: BTreeMap<String, BTreeSet<String>>,
    /// The added entries that neither the pins nor a client data reason permit.
    pub(super) disallowed: BTreeSet<String>,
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

    /// Returns the entries that the branch adds to the ledger.
    pub(super) fn additions(&self, ledger: &Entries) -> Additions {
        let commits = |pins: &Pins| {
            pins.iter()
                .map(|(section, pin)| (section.clone(), pin.commit.clone()))
                .collect::<BTreeMap<_, _>>()
        };
        let pins_unchanged = commits(&self.pins) == commits(&self.base_pins);
        let mut additions = Additions::default();
        for (id, entry) in ledger {
            if self.base_ledger.contains(id) {
                continue;
            }
            additions.added.insert(id.clone());
            if let Some(keys) = &entry.keys {
                additions.client_data.insert(id.clone(), keys.clone());
            } else if pins_unchanged && !self.extraction_changed(id) {
                additions.disallowed.insert(id.clone());
            }
        }
        additions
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
    use pob_core::Game;
    use pob_fixtures::DesktopFixture;

    use super::*;
    use crate::ledger::{self, Entry};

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
        let additions = branch.additions(&no_reasons(&[mods, bases, other_game, skill]));

        assert_eq!(additions.added, cases(&[mods, bases, other_game, skill]));
        assert_eq!(additions.disallowed, cases(&[bases, other_game, skill]));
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
        let ids = ["poe2/skills/Frost Bomb", "poe2/items/Desert Rune"];
        let additions = branch.additions(&no_reasons(&ids));

        assert_eq!(additions.disallowed, cases(&ids));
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
            let additions = branch.additions(&no_reasons(&[mods, bases, other_game]));
            assert_eq!(additions.disallowed, cases(&[bases, other_game]), "{table}");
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
        let ledger: Vec<&str> = allowed.iter().chain(denied).copied().collect();
        Ok(branch.additions(&no_reasons(&ledger)).disallowed)
    }

    fn cases(cases: &[&str]) -> BTreeSet<String> {
        cases.iter().map(|&case| case.to_owned()).collect()
    }

    /// Ledger entries without a reason.
    fn no_reasons(ids: &[&str]) -> Entries {
        let entry = Entry {
            reason: None,
            keys: None,
        };
        ids.iter()
            .map(|&id| (id.to_owned(), entry.clone()))
            .collect()
    }

    /// The `PoE` 2 entries of a ledger file with `text`.
    fn load_ledger(text: &str) -> Result<Entries, Box<dyn std::error::Error>> {
        let fixture = DesktopFixture::new("client_data_ledger")?;
        let file = fixture.root().join("poe2/tree.txt");
        fs::create_dir_all(fixture.root().join("poe2"))?;
        fs::write(&file, text)?;
        Ok(ledger::load(fixture.root(), Game::Poe2)?)
    }

    /// A branch that changes no pin.
    fn same_pins() -> Result<Branch, String> {
        let pins = "[poe2]\ncommit = 'c'\nclient_build = 334416\nextracted_tables = ['bases']";
        Ok(Branch {
            pins: parse_pins(pins)?,
            base_pins: parse_pins(pins)?,
            base_ledger: BTreeSet::new(),
        })
    }

    #[test]
    fn a_client_data_reason_allows_an_entry_without_a_pin_change()
    -> Result<(), Box<dyn std::error::Error>> {
        let id = "poe2/tree/Chaos Inoculation";
        let ledger = load_ledger(&format!(
            "# Client data: PassiveSkills.Stats overrides upstream TreeData/0_4/tree.lua:12. \
             Keys: Life, Minion.Life\n{id}\n"
        ))?;
        let additions = same_pins()?.additions(&ledger);

        assert_eq!(additions.added, cases(&[id]));
        let keys = cases(&["Life", "Minion.Life"]);
        assert_eq!(
            additions.client_data,
            BTreeMap::from([(id.to_owned(), keys)])
        );
        assert_eq!(additions.disallowed, BTreeSet::new());
        Ok(())
    }

    #[test]
    fn an_entry_without_a_client_data_reason_needs_a_pin_change()
    -> Result<(), Box<dyn std::error::Error>> {
        let reasoned = "poe2/tree/Chaos Inoculation";
        let bare = "poe2/tree/Eldritch Battery";
        // The marker must start the reason.
        let ledger = load_ledger(&format!(
            "# Upstream error. Client data: PassiveSkills.Stats\n{reasoned}\n{bare}\n"
        ))?;
        let additions = same_pins()?.additions(&ledger);

        assert_eq!(additions.client_data, BTreeMap::new());
        assert_eq!(additions.disallowed, cases(&[reasoned, bare]));
        Ok(())
    }

    #[test]
    fn a_client_data_reason_allows_only_its_own_entry() -> Result<(), Box<dyn std::error::Error>> {
        let client = "poe2/tree/Chaos Inoculation";
        let next_without_reason = "poe2/tree/Eldritch Battery";
        let next_with_reason = "poe2/tree/Iron Reflexes";
        let ledger = load_ledger(&format!(
            "# Client data: PassiveSkills.Stats overrides upstream TreeData/0_4/tree.lua:12. \
             Keys: Life\n{client}\n{next_without_reason}\n# upstream reads the wrong stat\n{next_with_reason}\n"
        ))?;
        let additions = same_pins()?.additions(&ledger);

        assert_eq!(additions.client_data.keys().collect::<Vec<_>>(), [client]);
        assert_eq!(
            additions.disallowed,
            cases(&[next_without_reason, next_with_reason])
        );
        Ok(())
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
