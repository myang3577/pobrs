//! Items that all builds of a game share.
//!
//! Each game has one file. It is a build that has only items, so it keeps all data of an item.

use std::path::PathBuf;

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, RawItem};

use super::SavedBuildsStore;
use crate::BuildError;
use crate::export::build_to_xml;

/// The shared items of both games in one directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedItemsStore {
    store: SavedBuildsStore,
}

impl SharedItemsStore {
    /// Creates a store that keeps the items in `dir`.
    #[must_use]
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            store: SavedBuildsStore::new(dir),
        }
    }

    /// Reads the items of a game. A file that cannot be read is an error, so a change never
    /// replaces it.
    fn read(&self, game: Game) -> Result<BuildDocument, BuildError> {
        let name = game.to_string();
        let exists = self.store.list()?.builds.iter().any(|b| b.path == name);
        let xml = if exists {
            self.store.load(&name)?
        } else {
            match game {
                Game::Poe1 => "<PathOfBuilding><Build/></PathOfBuilding>",
                Game::Poe2 => "<PathOfBuilding2><Build/></PathOfBuilding2>",
            }
            .to_owned()
        };
        Ok(BuildDocument::parse(&xml)?)
    }

    fn write(&self, doc: &BuildDocument) -> Result<(), BuildError> {
        self.store
            .save(&doc.game.to_string(), &build_to_xml(doc, None))
    }

    fn read_for_change(
        &self,
        game: Game,
        high_water: &mut u32,
    ) -> Result<BuildDocument, BuildError> {
        let doc = self.read(game)?;
        let last_id = doc.items.iter().map(|item| item.id).max().unwrap_or(0);
        *high_water = (*high_water).max(last_id);
        Ok(doc)
    }

    /// Lists the items of a game in the order in which they were added.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be read.
    pub fn list(&self, game: Game) -> Result<Vec<RawItem>, BuildError> {
        Ok(self.read(game)?.items)
    }

    /// Adds a copy of an item with an ID above the file's highest ID and the caller's
    /// high-water mark for the game. Updates the mark.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be read or written or there are no IDs left.
    pub fn add(&self, game: Game, item: &RawItem, high_water: &mut u32) -> Result<(), BuildError> {
        let mut doc = self.read_for_change(game, high_water)?;
        let id = high_water
            .checked_add(1)
            .ok_or_else(|| BuildError::InvalidInput("shared item ID overflow".to_owned()))?;
        doc.items.push(RawItem { id, ..item.clone() });
        self.write(&doc)?;
        *high_water = id;
        Ok(())
    }

    /// Removes an item. Updates the high-water mark before removing the ID.
    ///
    /// # Errors
    ///
    /// Returns an error if no item has the ID, or the file cannot be read or written.
    pub fn remove(&self, game: Game, id: u32, high_water: &mut u32) -> Result<(), BuildError> {
        let mut doc = self.read_for_change(game, high_water)?;
        let count = doc.items.len();
        doc.items.retain(|item| item.id != id);
        if doc.items.len() == count {
            return Err(BuildError::Storage(format!("shared item {id} not found")));
        }
        self.write(&doc)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::saved_builds::tests::TestResult;
    use crate::tests::TempDir;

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
        store.add(Game::Poe1, &item("First")?, &mut poe1_high_water)?;
        store.add(Game::Poe1, &item("Second")?, &mut poe1_high_water)?;
        store.add(Game::Poe2, &item("Other game")?, &mut poe2_high_water)?;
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
    fn a_damaged_file_is_an_error_and_stays() -> TestResult {
        let dir = TempDir::new("shared_items_damaged")?;
        let store = SharedItemsStore::new(&dir.0);
        let file = dir.0.join("poe1.xml");
        std::fs::write(&file, "<PathOfBuilding>")?;
        assert!(store.list(Game::Poe1).is_err());
        let mut high_water = 0;
        assert!(
            store
                .add(Game::Poe1, &item("New")?, &mut high_water)
                .is_err()
        );
        assert!(store.remove(Game::Poe1, 1, &mut high_water).is_err());
        assert_eq!(std::fs::read_to_string(&file)?, "<PathOfBuilding>");
        Ok(())
    }
}
