//! Tests for the items that all builds of a game share.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use pob_core::Game;

use super::shared_items::SharedItemView;
use crate::DesktopState;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

const RING: &str = "Rarity: RARE\nDoom Bite\nSteel Ring\n+10 to Strength";

pub(super) struct TempDir(pub(super) PathBuf);

impl TempDir {
    pub(super) fn new(label: &str) -> TestResult<Self> {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let name = format!("pobrs_{label}_{}_{nanos}", std::process::id());
        Ok(Self(std::env::temp_dir().join(name)))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn an_item_of_one_build_can_go_into_another_build_of_the_game() -> TestResult {
    let dir = TempDir::new("shared_items")?;
    let launch = || DesktopState::new(dir.0.join("builds"), dir.0.join("settings.json"));
    let state = launch();
    state.new_build(Game::Poe1)?;
    let view = state.add_item(RING)?;
    let shared = state.share_item(view.all_items[0].id)?;
    let expected = SharedItemView {
        id: 1,
        title: "Doom Bite — Steel Ring".to_owned(),
        raw: RING.to_owned(),
    };
    assert_eq!(shared, [expected]);
    assert!(state.share_item(99).is_err());

    // The other game has its own items.
    state.new_build(Game::Poe2)?;
    assert_eq!(state.list_shared_items()?, []);
    assert!(state.add_shared_item(1).is_err());

    // A new launch still has the item. It is a normal item of the build after that.
    let relaunched = launch();
    assert_eq!(relaunched.list_shared_items()?, shared);
    let added = relaunched.add_shared_item(1)?;
    assert_eq!(added.all_items[0].raw, RING);
    assert!(added.session.can_undo);
    assert_eq!(relaunched.delete_shared_item(1)?, []);
    assert!(relaunched.delete_shared_item(1).is_err());
    let kept = relaunched.build_view()?.ok_or("missing view")?;
    assert_eq!(kept.all_items.len(), 1);

    // Sharing raw item text directly (e.g., from a database drag) persists too.
    assert!(relaunched.share_item_text("   ").is_err());
    let from_text = relaunched.share_item_text(RING)?;
    assert_eq!(from_text.len(), 1);
    assert_eq!(from_text[0].raw, RING);
    Ok(())
}
