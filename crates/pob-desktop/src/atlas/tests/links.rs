//! GPUI tests for Atlas links: the Atlas home Import box, paste anywhere (on Builds and Atlas),
//! unsaved-changes guard on paste, list clipboard priority, text-field paste isolation, and Copy
//! link / Open on pathofexile.com round-trip.

use gpui::{ClipboardItem, Entity, Focusable, TestAppContext, VisualTestContext};
use pob_build::atlas::{AtlasLoadout, AtlasVariant};
use pob_core::Game;
use pob_core::tree_url::{ATLAS_URL_PREFIX, DecodedAtlasUrl, encode_atlas_url};

use super::{
    CHOICE_NODE, DELIRIUM_EFFECT, START_NEIGHBOR_A, START_NEIGHBOR_B, atlas_parts, click,
    click_node, open_atlas_shell, open_home, open_new_tree, save_atlas_as, settle, snapshot,
    start_atlas_tree,
};
use crate::DesktopApp;
use crate::actions::CopyObject;
use crate::atlas::loadouts::loadout_menu;
use crate::dialogs::unsaved_changes::DirtyDocument;
use crate::home::document_home::DocumentHome;
use crate::rail::ToolId;
use crate::tabs::TabId;
use crate::widgets::context_menu::test_support::run;
use crate::widgets::document_list::{EntryId, EntryKind};

fn secondary_key(key: &str) -> String {
    if cfg!(target_os = "macos") {
        format!("cmd-{key}")
    } else {
        format!("ctrl-{key}")
    }
}

fn paste_clipboard_key(text: &str, visual: &mut VisualTestContext) {
    visual.write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
    visual.simulate_keystrokes(&secondary_key("v"));
    settle(visual);
}

fn encode_or_panic(nodes: &[u32], choices: &[(u32, u32)]) -> String {
    match encode_atlas_url(&DecodedAtlasUrl {
        nodes: nodes.to_vec(),
        choices: choices.to_vec(),
    }) {
        Ok(url) => url,
        Err(err) => unreachable!("test atlas link must encode: {err}"),
    }
}

fn clipboard_text(visual: &VisualTestContext) -> Option<String> {
    visual.read_from_clipboard().and_then(|item| item.text())
}

fn is_atlas_home_open(app: &Entity<DesktopApp>, visual: &VisualTestContext) -> bool {
    app.read_with(visual, |app, cx| app.is_tool_home_open(ToolId::Atlas, cx))
}

#[gpui::test]
fn import_box_imports_valid_links_and_shows_inline_errors(cx: &mut TestAppContext) {
    let Some((shell, _)) = open_new_tree("atlas_links_import_box", cx) else {
        return;
    };
    let (app, visual) = (shell.app, shell.cx);

    // Build a valid link with both allocated path nodes and a choice effect, then reset clean.
    click_node(&app, visual, CHOICE_NODE);
    let (_, workspace) = atlas_parts(&app, visual);
    workspace.update(visual, |w, cx| w.choose(Some(DELIRIUM_EFFECT), cx));
    settle(visual);
    let expected = snapshot(&app, visual)
        .tree
        .active()
        .cloned()
        .unwrap_or_default();
    let valid_url = match expected.encode_url() {
        Ok(url) => url,
        Err(err) => unreachable!("valid loadout must encode: {err}"),
    };
    let bare_code = valid_url
        .strip_prefix(ATLAS_URL_PREFIX)
        .unwrap_or_default()
        .to_owned();

    // Start from a clean tree so the guard does not intervene while testing the Import box.
    save_atlas_as(&app, visual, "CleanBase");
    let home = open_home(&app, visual);
    assert!(visual.debug_bounds("atlas-home-import-input").is_some());
    assert!(visual.debug_bounds("atlas-home-import").is_some());
    assert!(visual.debug_bounds("atlas-home-import-hint").is_some());

    // Invalid input shows an inline error and stays on Atlas home.
    home.update(visual, |h, cx| h.set_import_text("not-an-atlas-link", cx));
    click(visual, "atlas-home-import");
    assert!(home.read_with(visual, |h, _| h.import_error().is_some()));
    assert!(visual.debug_bounds("atlas-home-import-error").is_some());
    assert!(app.read_with(visual, |app, cx| app.is_tool_home_open(ToolId::Atlas, cx)));

    // Unknown node IDs show an inline error that names every unknown ID.
    let unknown_url = encode_or_panic(&[START_NEIGHBOR_A, 64_998, 64_999], &[]);
    home.update(visual, |h, cx| h.set_import_text(&unknown_url, cx));
    click(visual, "atlas-home-import");
    let unknown_err = home
        .read_with(visual, |h, _| h.import_error().map(str::to_owned))
        .unwrap_or_default();
    assert!(
        unknown_err.contains("64998") && unknown_err.contains("64999"),
        "expected unknown node IDs in error, got: {unknown_err}"
    );
    assert!(app.read_with(visual, |app, cx| app.is_tool_home_open(ToolId::Atlas, cx)));

    // Valid full link imports a new unsaved Standard 3.30 tree and opens it.
    home.update(visual, |h, cx| h.set_import_text(&valid_url, cx));
    click(visual, "atlas-home-import");
    assert!(app.read_with(visual, |app, cx| !app.is_tool_home_open(ToolId::Atlas, cx)));
    let imported = snapshot(&app, visual);
    assert_eq!(imported.saved_name, None);
    assert!(imported.is_dirty);
    assert_eq!(imported.tree.tree_version, "3_30");
    assert_eq!(imported.tree.variant, AtlasVariant::Standard);
    assert_eq!(imported.tree.loadouts.len(), 1);
    let active = imported.tree.active().cloned().unwrap_or_default();
    assert_eq!(active.nodes, expected.nodes);
    assert_eq!(active.choices, expected.choices);

    // A bare code also imports cleanly after saving the current tree.
    save_atlas_as(&app, visual, "SavedFirst");
    let home = open_home(&app, visual);
    home.update(visual, |h, cx| h.set_import_text(&bare_code, cx));
    click(visual, "atlas-home-import");
    assert!(app.read_with(visual, |app, cx| !app.is_tool_home_open(ToolId::Atlas, cx)));
    let from_bare = snapshot(&app, visual);
    assert_eq!(from_bare.saved_name, None);
    assert_eq!(
        from_bare
            .tree
            .active()
            .map(|loadout| (&loadout.nodes, &loadout.choices)),
        Some((&expected.nodes, &expected.choices))
    );
}

#[gpui::test]
fn paste_anywhere_switches_between_builds_and_atlas(cx: &mut TestAppContext) {
    let Some(shell) = open_atlas_shell("atlas_links_paste_anywhere", cx) else {
        return;
    };
    let (app, visual) = (shell.app, shell.cx);
    assert_eq!(
        app.read_with(visual, |app, _| app.active_tool()),
        ToolId::Builds
    );

    // Pasting an atlas link while on Builds switches to Atlas and opens the imported tree.
    let link = encode_or_panic(&[START_NEIGHBOR_A, START_NEIGHBOR_B], &[]);
    paste_clipboard_key(&format!("Try this tree: {link}"), visual);
    assert_eq!(
        app.read_with(visual, |app, _| app.active_tool()),
        ToolId::Atlas
    );
    assert!(app.read_with(visual, |app, cx| !app.is_tool_home_open(ToolId::Atlas, cx)));
    let imported = snapshot(&app, visual);
    assert_eq!(imported.points.used, 2);
    assert_eq!(imported.saved_name, None);
    assert!(imported.is_dirty);

    // Save so the open atlas tree is clean, then paste a build link while on Atlas.
    save_atlas_as(&app, visual, "PastedAtlas");
    let build_link = "https://pobb.in/atlas_paste_test";
    paste_clipboard_key(build_link, visual);
    assert_eq!(
        app.read_with(visual, |app, _| app.active_tool()),
        ToolId::Builds
    );
    assert_eq!(
        app.read_with(visual, |app, _| app.active_tab()),
        Some(TabId::ImportExport)
    );
    let pasted_build = app.read_with(visual, |app, cx| {
        app.import_tab()
            .read(cx)
            .code_box()
            .read(cx)
            .input()
            .to_owned()
    });
    assert_eq!(pasted_build, build_link);

    // Leave the build import text field, then paste an atlas link with unknown node IDs: opens
    // Atlas home with the inline error without replacing the saved atlas tree.
    app.update(visual, |app, cx| app.select_tab(TabId::Tree, cx));
    settle(visual);
    let bad_link = encode_or_panic(&[65_123], &[]);
    paste_clipboard_key(&bad_link, visual);
    assert_eq!(
        app.read_with(visual, |app, _| app.active_tool()),
        ToolId::Atlas
    );
    assert!(is_atlas_home_open(&app, visual));
    let err = app
        .read_with(visual, |app, _| app.atlas_home())
        .and_then(|home| home.read_with(visual, |h, _| h.import_error().map(str::to_owned)))
        .unwrap_or_default();
    assert!(err.contains("65123"), "expected 65123 in error, got: {err}");
    assert_eq!(
        snapshot(&app, visual).saved_name.as_deref(),
        Some("PastedAtlas")
    );
}

#[gpui::test]
fn paste_guards_dirty_atlas_tree_with_cancel_discard_and_save(cx: &mut TestAppContext) {
    let Some(shell) = open_atlas_shell("atlas_links_paste_guard", cx) else {
        return;
    };
    let (app, visual) = (shell.app, shell.cx);
    start_atlas_tree(&app, visual);
    save_atlas_as(&app, visual, "Original");
    click_node(&app, visual, START_NEIGHBOR_A);
    assert!(snapshot(&app, visual).is_dirty);

    // Switch to Builds, then paste a new atlas link; the Atlas dirty guard must trigger.
    app.update_in(visual, |app, window, cx| {
        app.select_tool(ToolId::Builds, window, cx);
    });
    settle(visual);
    let incoming = encode_or_panic(&[START_NEIGHBOR_B], &[]);
    paste_clipboard_key(&incoming, visual);
    assert_eq!(
        app.read_with(visual, |app, _| app.active_tool()),
        ToolId::Atlas
    );
    let dirty = app.read_with(visual, DesktopApp::pending_guard_dirty_documents);
    assert_eq!(
        dirty,
        vec![DirtyDocument {
            tool: ToolId::Atlas,
            name: Some("Original".to_owned()),
        }]
    );

    // Cancel keeps the dirty Original tree untouched.
    click(visual, "unsaved-cancel");
    let after_cancel = snapshot(&app, visual);
    assert_eq!(after_cancel.saved_name.as_deref(), Some("Original"));
    assert!(
        after_cancel
            .tree
            .active()
            .is_some_and(|l| l.nodes.contains(&START_NEIGHBOR_A))
    );

    // Paste again and choose Save: Original saves its edit, then the pasted link opens.
    paste_clipboard_key(&incoming, visual);
    assert!(!app.read_with(visual, |app, cx| {
        app.pending_guard_dirty_documents(cx).is_empty()
    }));
    app.update_in(visual, |app, window, cx| {
        app.save_and_complete_guard(window, cx);
    });
    settle(visual);
    let after_save = snapshot(&app, visual);
    assert_eq!(after_save.saved_name, None);
    assert!(
        after_save
            .tree
            .active()
            .is_some_and(|l| l.nodes.contains(&START_NEIGHBOR_B) && l.nodes.len() == 1)
    );
    let (controller, _) = atlas_parts(&app, visual);
    let saved_original = controller.read_with(visual, |c, _| {
        c.session().library().load_atlas_tree("Original")
    });
    assert!(saved_original.is_ok_and(|doc| {
        doc.active()
            .is_some_and(|l| l.nodes.contains(&START_NEIGHBOR_A))
    }));

    // The imported tree is now dirty; pasting another link and choosing Don't Save replaces it.
    let second = encode_or_panic(&[START_NEIGHBOR_A], &[]);
    paste_clipboard_key(&second, visual);
    assert!(app.read_with(visual, |app, cx| {
        !app.pending_guard_dirty_documents(cx).is_empty()
    }));
    app.update_in(visual, |app, window, cx| {
        app.discard_pending_guard(window, cx);
    });
    settle(visual);
    let after_discard = snapshot(&app, visual);
    assert!(
        after_discard
            .tree
            .active()
            .is_some_and(|l| l.nodes.contains(&START_NEIGHBOR_A) && l.nodes.len() == 1)
    );
}

#[gpui::test]
fn atlas_home_list_clipboard_has_priority_over_atlas_link_paste(cx: &mut TestAppContext) {
    let Some(shell) = open_atlas_shell("atlas_links_clipboard_priority", cx) else {
        return;
    };
    let (app, visual) = (shell.app, shell.cx);
    start_atlas_tree(&app, visual);
    save_atlas_as(&app, visual, "Mapping");
    let home = open_home(&app, visual);

    // Copy the saved row into the list clipboard.
    home.update(visual, |h, cx| {
        h.select_row(
            EntryId {
                kind: EntryKind::Document,
                path: "Mapping".to_owned(),
            },
            cx,
        );
    });
    visual.dispatch_action(CopyObject);
    settle(visual);
    assert!(home.read_with(visual, |h, _| h.has_clipboard()));

    // With an atlas link on the system clipboard, Mod+V pastes the list entry first.
    let link = encode_or_panic(&[START_NEIGHBOR_B], &[]);
    paste_clipboard_key(&link, visual);
    assert!(app.read_with(visual, |app, cx| app.is_tool_home_open(ToolId::Atlas, cx)));
    assert_eq!(
        home.read_with(visual, |h, _| h.pending_label()),
        Some("Copy Atlas Tree".to_owned())
    );
    assert_eq!(
        snapshot(&app, visual).saved_name.as_deref(),
        Some("Mapping")
    );

    // Once the list clipboard is consumed and the inline form is closed, Mod+V imports the link.
    home.update_in(visual, DocumentHome::cancel_pending);
    settle(visual);
    assert!(!home.read_with(visual, |h, _| h.has_clipboard()));
    paste_clipboard_key(&link, visual);
    assert!(app.read_with(visual, |app, cx| !app.is_tool_home_open(ToolId::Atlas, cx)));
    assert_eq!(snapshot(&app, visual).saved_name, None);
    assert!(
        snapshot(&app, visual)
            .tree
            .active()
            .is_some_and(|l| l.nodes.contains(&START_NEIGHBOR_B))
    );
}

#[gpui::test]
fn copy_link_mod_c_loadout_menu_and_open_url_round_trip(cx: &mut TestAppContext) {
    let Some((shell, workspace)) = open_new_tree("atlas_links_copy_open", cx) else {
        return;
    };
    let (app, visual) = (shell.app, shell.cx);

    // Loadout 1: choice node + Delirium effect.
    click_node(&app, visual, CHOICE_NODE);
    workspace.update(visual, |w, cx| w.choose(Some(DELIRIUM_EFFECT), cx));
    settle(visual);
    let loadout_one = snapshot(&app, visual)
        .tree
        .active()
        .cloned()
        .unwrap_or_default();

    // Loadout 2: single start neighbor.
    click(visual, "atlas-loadout-add");
    click_node(&app, visual, START_NEIGHBOR_B);
    let loadout_two = snapshot(&app, visual)
        .tree
        .active()
        .cloned()
        .unwrap_or_default();

    // Switch back to Loadout 1 and test sidebar Copy link button.
    click(visual, "atlas-loadout-0");
    visual.write_to_clipboard(ClipboardItem::new_string(String::new()));
    click(visual, "atlas-copy-link");
    let copied = clipboard_text(visual).unwrap_or_default();
    assert!(copied.starts_with(ATLAS_URL_PREFIX), "{copied}");
    let decoded_one = match AtlasLoadout::decode_url(&loadout_one.name, &copied) {
        Ok(loadout) => loadout,
        Err(err) => unreachable!("copied link must decode: {err}"),
    };
    assert_eq!(decoded_one, loadout_one);

    // Mod+C with nothing hovered copies the active loadout link.
    visual.write_to_clipboard(ClipboardItem::new_string(String::new()));
    visual.dispatch_action(CopyObject);
    settle(visual);
    assert_eq!(clipboard_text(visual).as_deref(), Some(copied.as_str()));

    // Mod+C while hovering a canvas node does not overwrite the clipboard with the tree link.
    let canvas = workspace.read_with(visual, |w, _| w.canvas().cloned());
    if let Some(canvas) = canvas {
        canvas.update(visual, |c, cx| {
            c.set_hovered_node_for_test(Some(START_NEIGHBOR_A), cx);
        });
        visual.write_to_clipboard(ClipboardItem::new_string("kept".to_owned()));
        visual.dispatch_action(CopyObject);
        settle(visual);
        assert_eq!(clipboard_text(visual).as_deref(), Some("kept"));
        canvas.update(visual, |c, cx| c.set_hovered_node_for_test(None, cx));
    }

    // Open on pathofexile.com opens the exact same official URL.
    click(visual, "atlas-open-url");
    assert_eq!(visual.opened_url().as_deref(), Some(copied.as_str()));

    // Per-loadout context menu "Copy link" copies Loadout 2 without switching loadouts.
    let menu = visual.update(|_, _| loadout_menu(1, 2, &workspace.downgrade()));
    assert!(run(&menu, "Copy link", visual).is_ok());
    settle(visual);
    let copied_two = clipboard_text(visual).unwrap_or_default();
    let decoded_two = match AtlasLoadout::decode_url(&loadout_two.name, &copied_two) {
        Ok(loadout) => loadout,
        Err(err) => unreachable!("loadout 2 link must decode: {err}"),
    };
    assert_eq!(decoded_two, loadout_two);
    assert_eq!(snapshot(&app, visual).tree.active_loadout, 0);
}

#[gpui::test]
fn text_field_paste_is_unaffected_by_atlas_link_paste_anywhere(cx: &mut TestAppContext) {
    let Some(shell) = open_atlas_shell("atlas_links_text_field_paste", cx) else {
        return;
    };
    let (app, visual) = (shell.app, shell.cx);
    let home = open_home(&app, visual);
    let link = encode_or_panic(&[START_NEIGHBOR_A], &[]);

    // Focus the Import box input and paste: text lands in the input and does not auto-import.
    let input = home.read_with(visual, |h, _| h.import_input().clone());
    let focus = input.read_with(visual, Focusable::focus_handle);
    visual.update(|window, cx| window.focus(&focus, cx));
    paste_clipboard_key(&link, visual);
    assert_eq!(input.read_with(visual, |i, _| i.text().to_owned()), link);
    assert!(is_atlas_home_open(&app, visual));
    assert!(!app.read_with(visual, |app, cx| {
        app.atlas_controller().read(cx).has_document()
    }));

    // Inside the atlas window's search field, pasting an atlas link stays in the search input.
    click(visual, "atlas-new");
    let (_, workspace) = atlas_parts(&app, visual);
    let search = workspace.read_with(visual, |w, _| w.search_input().clone());
    let search_focus = search.read_with(visual, Focusable::focus_handle);
    visual.update(|window, cx| window.focus(&search_focus, cx));
    paste_clipboard_key(&link, visual);
    assert_eq!(search.read_with(visual, |i, _| i.text().to_owned()), link);
    assert_eq!(snapshot(&app, visual).points.used, 0);
}

fn assert_poe2_empty_state(app: &Entity<DesktopApp>, visual: &mut VisualTestContext) {
    assert_eq!(
        app.read_with(visual, |app, _| app.active_tool()),
        ToolId::Atlas
    );
    assert!(visual.debug_bounds("atlas-poe2-empty").is_some());
    assert!(visual.debug_bounds("atlas-switch-poe1").is_some());
}

#[gpui::test]
fn poe2_paste_and_import_box_show_empty_state_without_touching_session(cx: &mut TestAppContext) {
    let Some(shell) = open_atlas_shell("atlas_links_poe2_paste", cx) else {
        return;
    };
    let (app, session, visual) = (shell.app, shell.session, shell.cx);
    let (controller, _) = atlas_parts(&app, visual);

    // Switch to PoE 2 before any atlas tree is opened: pasting an atlas link from Builds switches
    // to Atlas to show the PoE 2 empty state and leaves AtlasSession untouched.
    session.update(visual, |session, cx| session.switch_game(Game::Poe2, cx));
    settle(visual);
    let valid_link = encode_or_panic(&[START_NEIGHBOR_A, START_NEIGHBOR_B], &[]);
    paste_clipboard_key(&valid_link, visual);
    assert_poe2_empty_state(&app, visual);
    assert!(visual.debug_bounds("rail-dirty-atlas").is_none());
    assert!(!controller.read_with(visual, |c, _| c.has_document()));
    assert!(!controller.read_with(visual, |c, _| c.is_dirty()));
    assert!(!app.read_with(visual, |app, _| app.is_unsaved_prompt_open()));

    // Switch back to PoE 1, save a clean atlas tree, then switch back to Builds in PoE 2.
    click(visual, "atlas-switch-poe1");
    start_atlas_tree(&app, visual);
    click_node(&app, visual, START_NEIGHBOR_A);
    save_atlas_as(&app, visual, "SavedPoe1");
    let before = snapshot(&app, visual);
    let home = open_home(&app, visual);
    app.update_in(visual, |app, window, cx| {
        app.select_tool(ToolId::Builds, window, cx);
    });
    session.update(visual, |session, cx| session.switch_game(Game::Poe2, cx));
    settle(visual);

    // Pasting a valid link, an unknown-node link, or submitting the hidden Import box in PoE 2
    // must switch to the PoE 2 empty state without mutating or dirtying the open PoE 1 tree.
    paste_clipboard_key(&valid_link, visual);
    assert_poe2_empty_state(&app, visual);
    assert_eq!(snapshot(&app, visual), before);

    let unknown_link = encode_or_panic(&[65_123], &[]);
    paste_clipboard_key(&unknown_link, visual);
    assert_poe2_empty_state(&app, visual);
    assert_eq!(snapshot(&app, visual), before);

    home.update(visual, |h, cx| {
        h.set_import_text(&valid_link, cx);
        h.submit_import(cx);
    });
    settle(visual);
    assert_poe2_empty_state(&app, visual);
    assert_eq!(snapshot(&app, visual), before);
    assert!(home.read_with(visual, |h, _| h.import_error().is_none()));
}
