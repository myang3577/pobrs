//! Items that all builds of a game share.
//!
//! Each game has one JSON file of items, `<game>.json`. It keeps all data of an item.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use pob_core::Game;
use pob_core::build_xml::RawItem;

use super::files::write_atomically;
use crate::BuildError;

/// The shared items of both games in one directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedItemsStore {
    dir: PathBuf,
}

fn storage_error(action: &str, file: &Path, err: &impl std::fmt::Display) -> BuildError {
    BuildError::Storage(format!(
        "cannot {action} shared items file '{}': {err}",
        file.display()
    ))
}

impl SharedItemsStore {
    /// Creates a store that keeps the items in `dir`.
    #[must_use]
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    fn file(&self, game: Game) -> PathBuf {
        self.dir.join(format!("{game}.json"))
    }

    /// Reads the items of a game. A file that cannot be read is an error, so a change never
    /// replaces it.
    fn read(&self, game: Game) -> Result<Vec<RawItem>, BuildError> {
        let file = self.file(game);
        match fs::read(&file) {
            Ok(bytes) => {
                serde_json::from_slice(&bytes).map_err(|err| storage_error("read", &file, &err))
            }
            Err(err) if err.kind() == ErrorKind::NotFound => Ok(Vec::new()),
            Err(err) => Err(storage_error("read", &file, &err)),
        }
    }

    fn write(&self, game: Game, items: &[RawItem]) -> Result<(), BuildError> {
        let file = self.file(game);
        let bytes =
            serde_json::to_vec_pretty(items).map_err(|err| storage_error("write", &file, &err))?;
        fs::create_dir_all(&self.dir).map_err(|err| storage_error("write", &file, &err))?;
        write_atomically(&file, &bytes).map_err(|err| storage_error("write", &file, &err))
    }

    fn read_for_change(
        &self,
        game: Game,
        high_water: &mut u32,
    ) -> Result<Vec<RawItem>, BuildError> {
        let items = self.read(game)?;
        let last_id = items.iter().map(|item| item.id).max().unwrap_or(0);
        *high_water = (*high_water).max(last_id);
        Ok(items)
    }

    /// Lists the items of a game in the order in which they were added.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be read.
    pub fn list(&self, game: Game) -> Result<Vec<RawItem>, BuildError> {
        self.read(game)
    }

    /// Adds copies of `new_items` with IDs above the file's highest ID and the caller's
    /// high-water mark for the game. Updates the mark. With `skip_known`, it does not add an item
    /// whose text is the text of an item of the file. Returns the count of added items.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be read or written or there are no IDs left.
    pub fn add(
        &self,
        game: Game,
        new_items: &[RawItem],
        skip_known: bool,
        high_water: &mut u32,
    ) -> Result<usize, BuildError> {
        let mut items = self.read_for_change(game, high_water)?;
        let count = items.len();
        let mut next_id = *high_water;
        for item in new_items {
            if skip_known && items.iter().any(|known| known.text == item.text) {
                continue;
            }
            next_id = next_id
                .checked_add(1)
                .ok_or_else(|| BuildError::InvalidInput("shared item ID overflow".to_owned()))?;
            items.push(RawItem {
                id: next_id,
                ..item.clone()
            });
        }
        let added = items.len() - count;
        if added > 0 {
            self.write(game, &items)?;
            *high_water = next_id;
        }
        Ok(added)
    }

    /// Removes an item. Updates the high-water mark before removing the ID.
    ///
    /// # Errors
    ///
    /// Returns an error if no item has the ID, or the file cannot be read or written.
    pub fn remove(&self, game: Game, id: u32, high_water: &mut u32) -> Result<(), BuildError> {
        let mut items = self.read_for_change(game, high_water)?;
        let count = items.len();
        items.retain(|item| item.id != id);
        if items.len() == count {
            return Err(BuildError::Storage(format!("shared item {id} not found")));
        }
        self.write(game, &items)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::saved_builds::tests::TestResult;
    use crate::tests::TempDir;
    use pob_core::build_xml::BuildDocument;

    fn item(text: &str) -> Result<RawItem, BuildError> {
        let doc = BuildDocument::parse(&format!(
            "<PathOfBuilding><Build/><Items><Item id=\"7\" variant=\"2\" future=\"kept\">\
             {text}<ModRange id=\"1\" range=\"0.25\"/></Item></Items></PathOfBuilding>"
        ))?;
        Ok(doc.items[0].clone())
    }

    fn texts(store: &SharedItemsStore, game: Game) -> Result<Vec<(u32, String)>, BuildError> {
        Ok(store
            .list(game)?
            .into_iter()
            .map(|item| (item.id, item.text))
            .collect())
    }

    #[test]
    fn keeps_all_data_of_the_items_of_each_game() -> TestResult {
        let dir = TempDir::new("shared_items")?;
        let store = SharedItemsStore::new(dir.0.join("shared"));
        assert_eq!(store.list(Game::Poe1)?, []);
        assert!(!dir.0.join("shared").exists());

        let mut poe1_high_water = 0;
        let mut poe2_high_water = 0;
        store.add(Game::Poe1, &[item("First")?], false, &mut poe1_high_water)?;
        store.add(Game::Poe1, &[item("Second")?], false, &mut poe1_high_water)?;
        store.add(
            Game::Poe2,
            &[item("Other game")?],
            false,
            &mut poe2_high_water,
        )?;
        assert!(dir.0.join("shared/poe1.json").is_file());
        assert_eq!(
            store.list(Game::Poe1)?,
            [
                RawItem {
                    id: 1,
                    ..item("First")?
                },
                RawItem {
                    id: 2,
                    ..item("Second")?
                },
            ]
        );

        store.remove(Game::Poe1, 1, &mut poe1_high_water)?;
        assert!(store.remove(Game::Poe1, 1, &mut poe1_high_water).is_err());
        assert_eq!(texts(&store, Game::Poe1)?, [(2, "Second".to_owned())]);
        assert_eq!(texts(&store, Game::Poe2)?, [(1, "Other game".to_owned())]);
        Ok(())
    }

    #[test]
    fn adds_only_new_texts_when_it_skips_known_items() -> TestResult {
        let dir = TempDir::new("shared_items_skip_known")?;
        let store = SharedItemsStore::new(&dir.0);
        let mut high_water = 0;
        store.add(Game::Poe1, &[item("Known")?], false, &mut high_water)?;
        let added = store.add(
            Game::Poe1,
            &[item("Known")?, item("New")?],
            true,
            &mut high_water,
        )?;
        assert_eq!(added, 1);
        assert_eq!(
            texts(&store, Game::Poe1)?,
            [(1, "Known".to_owned()), (2, "New".to_owned())]
        );
        Ok(())
    }

    #[test]
    fn a_damaged_file_is_an_error_and_stays() -> TestResult {
        let dir = TempDir::new("shared_items_damaged")?;
        let store = SharedItemsStore::new(&dir.0);
        let file = dir.0.join("poe1.json");
        fs::write(&file, "[{")?;
        assert!(store.list(Game::Poe1).is_err());
        let mut high_water = 0;
        assert!(
            store
                .add(Game::Poe1, &[item("New")?], false, &mut high_water)
                .is_err()
        );
        assert!(store.remove(Game::Poe1, 1, &mut high_water).is_err());
        assert_eq!(fs::read_to_string(&file)?, "[{");
        Ok(())
    }
}
