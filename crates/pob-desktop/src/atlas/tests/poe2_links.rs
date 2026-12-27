//! GPUI tests for `PoE` 2 `pobrs-atlas:` share codes: footer copy, `Mod+C`, loadout menu copy,
//! Import box validation and import, Master keystone totals in the sidebar, and paste anywhere
//! across games.

use gpui::{ClipboardItem, TestAppContext};
use pob_build::atlas::AtlasLoadout;
use pob_core::Game;
use pob_core::tree_url::{ATLAS_CODE_PREFIX, DecodedAtlasUrl, encode_atlas_url};

use super::poe2::{POE2_BREACH_NODE, POE2_CORE_NODE, POE2_RITUAL_NODE};
use super::{
    START_NEIGHBOR_A, active_game, assert_dirty_guard, assert_hover_skips_copy,
    assert_mod_c_copies, atlas_parts, click, click_node, clipboard_text, discard_guard, more_menu,
    open_atlas_shell, open_game_window, open_home, paste_clipboard_key, run_more_menu,
    save_atlas_as, select_loadout, settle, show_atlas_tree, snapshot,
};
use crate::dialogs::unsaved_changes::DirtyDocument;
use crate::rail::ToolId;
use crate::widgets::context_menu::test_support::entry;

fn encode_poe2_code(nodes: &[u32], master_keystones: &[&str]) -> String {
    let loadout = AtlasLoadout {
        name: "Loadout 1".to_owned(),
        nodes: nodes.iter().copied().collect(),
        choices: std::collections::BTreeMap::new(),
        master_keystones: master_keystones.iter().map(|&k| k.to_owned()).collect(),
        active_master: (!master_keystones.is_empty()).then(|| "Doryani".to_owned()),
    };
    match loadout.encode_code("1_0") {
        Ok(code) => code,
        Err(err) => unreachable!("test PoE 2 code must encode: {err}"),
    }
}

#[gpui::test]
fn copy_pobrs_code_mod_c_loadout_menu_and_import_box_round_trip(cx: &mut TestAppContext) {
    let Some((_fixture, (app, _, mut visual))) =
        open_game_window("atlas_poe2_codes", Game::Poe2, cx)
    else {
        return;
    };
    let visual = &mut visual;
    show_atlas_tree(&app, visual);
    let (_, workspace) = atlas_parts(&app, visual);

    // Loadout 1: Core + Breach nodes; Loadout 2: Ritual node.
    click_node(&app, visual, POE2_CORE_NODE);
    click_node(&app, visual, POE2_BREACH_NODE);
    let loadout_one = snapshot(&app, visual)
        .tree
        .active()
        .cloned()
        .unwrap_or_default();
    run_more_menu(&workspace, "New loadout", visual);
    click_node(&app, visual, POE2_RITUAL_NODE);
    let loadout_two = snapshot(&app, visual)
        .tree
        .active()
        .cloned()
        .unwrap_or_default();

    // Footer has Copy pobrs code and no Open on website button.
    select_loadout(&workspace, 0, visual);
    assert!(visual.debug_bounds("atlas-copy-code").is_some());
    assert!(visual.debug_bounds("atlas-open-url").is_none());
    visual.write_to_clipboard(ClipboardItem::new_string(String::new()));
    click(visual, "atlas-copy-code");
    let copied = clipboard_text(visual).unwrap_or_default();
    assert!(copied.starts_with(ATLAS_CODE_PREFIX), "{copied}");
    assert_eq!(
        AtlasLoadout::decode_code(&loadout_one.name, &copied).ok(),
        Some(("1_0".to_owned(), loadout_one))
    );

    // Mod+C copies when unhovered and skips while hovering a canvas node.
    assert_mod_c_copies(&copied, visual);
    assert_hover_skips_copy(&workspace, POE2_CORE_NODE, visual);

    // Toolbar "..." menu says "Copy pobrs code" and copies the active loadout.
    select_loadout(&workspace, 1, visual);
    let menu = more_menu(&workspace, visual);
    assert!(entry(&menu, "Copy link").is_err());
    run_more_menu(&workspace, "Copy pobrs code", visual);
    let copied_two = clipboard_text(visual).unwrap_or_default();
    assert_eq!(
        AtlasLoadout::decode_code(&loadout_two.name, &copied_two).ok(),
        Some(("1_0".to_owned(), loadout_two))
    );
    assert_eq!(snapshot(&app, visual).tree.active_loadout, 1);

    // Save clean, open Atlas home, and test Import box errors and Master keystone import.
    save_atlas_as(&app, visual, "CleanPoe2");
    let home = open_home(&app, visual);
    home.update(visual, |h, cx| {
        h.set_import_text("pobrs-atlas:not-valid-base64!!!", cx);
    });
    click(visual, "atlas-home-import");
    assert!(home.read_with(visual, |h, _| h.import_error().is_some()));

    let unknown_code = encode_poe2_code(&[POE2_CORE_NODE, 64_999], &[]);
    home.update(visual, |h, cx| h.set_import_text(&unknown_code, cx));
    click(visual, "atlas-home-import");
    let err = home
        .read_with(visual, |h, _| h.import_error().map(str::to_owned))
        .unwrap_or_default();
    assert!(err.contains("64999"), "expected 64999 in error: {err}");

    let with_master = encode_poe2_code(&[POE2_CORE_NODE, POE2_BREACH_NODE], &["DoryaniKeystone1"]);
    home.update(visual, |h, cx| h.set_import_text(&with_master, cx));
    click(visual, "atlas-home-import");
    assert!(app.read_with(visual, |app, _| !app.is_tool_home_open(ToolId::Atlas)));
    let imported = snapshot(&app, visual);
    assert_eq!(imported.tree.game, Game::Poe2);
    assert_eq!(imported.saved_name, None);
    assert!(imported.is_dirty);
    assert_eq!(imported.points.used, 2);
    assert_eq!(imported.master_points.used, 1);
    assert!(
        visual
            .debug_bounds("atlas-master-keystone-DoryaniKeystone1")
            .is_some()
    );
    assert!(
        visual
            .debug_bounds("atlas-total-group-master-Doryani")
            .is_some()
    );
}

#[gpui::test]
fn paste_anywhere_imports_poe2_code_and_switches_window_game(cx: &mut TestAppContext) {
    let Some(shell) = open_atlas_shell("atlas_poe2_paste_switch", cx) else {
        return;
    };
    let (app, session, visual) = (shell.app, shell.session, shell.cx);
    assert_eq!(active_game(&session, visual), Game::Poe1);

    // Pasting a PoE 2 pobrs code from Builds switches to Atlas, imports it, and switches to PoE 2.
    let poe2_code = encode_poe2_code(&[POE2_CORE_NODE, POE2_BREACH_NODE], &[]);
    paste_clipboard_key(&format!("Check out my atlas: {poe2_code}"), visual);
    assert_eq!(
        app.read_with(visual, |app, _| app.active_tool()),
        Some(ToolId::Atlas)
    );
    assert_eq!(active_game(&session, visual), Game::Poe2);
    let imported = snapshot(&app, visual);
    assert_eq!(imported.tree.game, Game::Poe2);
    assert_eq!(imported.points.used, 2);
    assert!(imported.is_dirty);

    // Save clean, then paste a PoE 1 official link to switch back to PoE 1.
    save_atlas_as(&app, visual, "PastedPoe2");
    let poe1_link = match encode_atlas_url(&DecodedAtlasUrl {
        nodes: vec![START_NEIGHBOR_A],
        choices: Vec::new(),
    }) {
        Ok(url) => url,
        Err(err) => unreachable!("test PoE 1 link must encode: {err}"),
    };
    paste_clipboard_key(&poe1_link, visual);
    assert_eq!(active_game(&session, visual), Game::Poe1);
    assert_eq!(snapshot(&app, visual).tree.game, Game::Poe1);
    assert_eq!(snapshot(&app, visual).points.used, 1);

    // The dirty PoE 1 build stays open, so a PoE 2 code asks only about the open PoE 2 tree.
    session.update(visual, |s, cx| {
        s.run_edit(|session| session.update_notes("Unsaved".to_owned()), cx);
    });
    settle(visual);
    paste_clipboard_key(&poe2_code, visual);
    assert!(!app.read_with(visual, |app, _| app.is_unsaved_prompt_open()));
    assert_eq!(active_game(&session, visual), Game::Poe2);
    assert_eq!(snapshot(&app, visual).saved_name, None);

    app.update(visual, |app, cx| app.request_switch_game(Game::Poe1, cx));
    settle(visual);
    assert!(session.read_with(visual, |s, _| s.is_dirty()));
    assert_eq!(snapshot(&app, visual).points.used, 1);
    paste_clipboard_key(&poe2_code, visual);
    assert_dirty_guard(
        &app,
        &[DirtyDocument {
            game: Game::Poe2,
            tool: ToolId::Atlas,
            name: None,
        }],
        visual,
    );
    discard_guard(&app, visual);
    assert_eq!(active_game(&session, visual), Game::Poe2);
    assert_eq!(snapshot(&app, visual).tree.game, Game::Poe2);
}
