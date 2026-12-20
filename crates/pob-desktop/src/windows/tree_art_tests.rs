//! Tests of the tree art of the builds that agents open in sessions without a window.

use gpui::TestAppContext;
use pob_core::Game;
use pob_data_gen::default_tree_version;
use pob_fixtures::DesktopFixture;
use pob_session::SessionKind;

use super::tree_art::warm_agent_sessions;
use crate::tabs::tree::raster::art_cache::TreeArtCache;
use crate::tabs::tree::test_support::sessions_with_art;

#[gpui::test]
fn a_session_without_a_window_decodes_the_art_of_its_tree(cx: &mut TestAppContext) {
    let result = check_a_session_without_a_window_decodes_the_art_of_its_tree(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_a_session_without_a_window_decodes_the_art_of_its_tree(
    cx: &mut TestAppContext,
) -> Result<(), Box<dyn std::error::Error>> {
    let fixture = DesktopFixture::new("agent_tree_art")?;
    let sessions = sessions_with_art(&fixture)?;
    cx.update(|cx| warm_agent_sessions(&sessions, cx));
    let decoded = |cx: &mut TestAppContext| {
        let cache = cx.update(|cx| cx.default_global::<TreeArtCache>().clone());
        cache
            .art(
                sessions.assets(),
                Game::Poe1,
                default_tree_version(Game::Poe1),
            )
            .map(|art| art.pixmaps.decoded())
    };

    // The Tree tab of a window decodes the art of its own build.
    let _ = sessions.open(SessionKind::Window, Game::Poe1);
    cx.run_until_parked();
    assert_eq!(decoded(cx)?, 0);

    let _ = sessions.open(SessionKind::Windowless, Game::Poe1);
    cx.run_until_parked();
    assert!(decoded(cx)? > 0, "the art of the agent's tree decodes");
    Ok(())
}
