//! Build sharing (Generate, Copy, Export Support) and the game data forms.

use std::path::PathBuf;

use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};
use pob_core::Game;
use pob_fixtures::DesktopFixture;
use rubigo::TextInput;

use super::{notice, open_import, write_both_games};
use pob_desktop::tabs::import::ImportTab;

#[gpui::test]
fn generates_a_code_that_copy_takes_and_a_change_makes_stale(cx: &mut TestAppContext) {
    let Ok(fixture) = DesktopFixture::new("import_share_code") else {
        return;
    };
    let (_, store, tab, cx) = open_import(&fixture, cx);
    assert_eq!(tab.read_with(cx, ImportTab::share_code), None);

    tab.update(cx, ImportTab::generate);
    cx.run_until_parked();
    let code = tab.read_with(cx, ImportTab::share_code);
    assert!(code.as_ref().is_some_and(|code| !code.is_empty()));
    assert_eq!(notice(&store, cx), "Exported the active build.");
    let field = tab.read_with(cx, |tab, cx| tab.code_field().read(cx).text().to_string());
    assert_eq!(Some(field), code);

    tab.update(cx, ImportTab::copy_code);
    assert_eq!(cx.read_from_clipboard().and_then(|item| item.text()), code);
    assert_eq!(
        tab.read_with(cx, ImportTab::share_code),
        None,
        "Copy empties the box"
    );

    tab.update(cx, ImportTab::generate);
    cx.run_until_parked();
    store.update(cx, |store, cx| {
        store.set_build_header(Some(20), "Marauder".to_owned(), None, None, cx);
    });
    cx.run_until_parked();
    assert_eq!(
        tab.read_with(cx, ImportTab::share_code),
        None,
        "a change of the build makes the code stale"
    );
}

#[gpui::test]
fn export_support_is_a_setting_of_the_build(cx: &mut TestAppContext) {
    let Ok(fixture) = DesktopFixture::new("import_export_support") else {
        return;
    };
    let (_, store, _, cx) = open_import(&fixture, cx);
    assert!(store.read_with(cx, |store, _| {
        store.build().is_some_and(|b| !b.export_party)
    }));
    let checkbox = cx.debug_bounds("export-support");
    assert!(checkbox.is_some(), "Export Support is visible");
    let Some(checkbox) = checkbox else {
        return;
    };
    cx.simulate_click(checkbox.center(), Modifiers::default());
    cx.run_until_parked();
    let on = store.read_with(cx, |store, _| store.build().is_some_and(|b| b.export_party));
    assert!(on);
}

/// The directory field of the `PoE` 1 game data.
fn poe1_dir_input(
    tab: &Entity<ImportTab>,
    cx: &mut VisualTestContext,
) -> Option<Entity<TextInput>> {
    let input = tab.read_with(cx, |tab, _| tab.data_dir_input(Game::Poe1).cloned());
    assert!(input.is_some(), "the PoE 1 data directory field exists");
    input
}

#[gpui::test]
fn browse_fills_the_data_directory_without_a_load_and_ignores_cancel(cx: &mut TestAppContext) {
    let Ok(fixture) = DesktopFixture::new("import_browse") else {
        return;
    };
    let (_, store, tab, cx) = open_import(&fixture, cx);
    let Some(input) = poe1_dir_input(&tab, cx) else {
        return;
    };
    let notice_before = notice(&store, cx);

    tab.update(cx, |tab, cx| tab.browse_data_dir(Game::Poe1, cx));
    assert!(cx.did_prompt_for_paths());
    cx.simulate_path_prompt_response(|_| Some(vec![PathBuf::from("/mock/poe1-data")]));
    cx.run_until_parked();
    assert_eq!(
        input.read_with(cx, |input, _| input.text().to_string()),
        "/mock/poe1-data"
    );
    assert_eq!(notice(&store, cx), notice_before, "Browse does not load");

    tab.update(cx, |tab, cx| tab.browse_data_dir(Game::Poe1, cx));
    cx.simulate_path_prompt_response(|_| None);
    cx.run_until_parked();
    assert_eq!(
        input.read_with(cx, |input, _| input.text().to_string()),
        "/mock/poe1-data"
    );
}

#[gpui::test]
fn load_reads_the_typed_directory(cx: &mut TestAppContext) {
    let Ok(fixture) = DesktopFixture::new("import_load_data") else {
        return;
    };
    let (_, store, tab, cx) = open_import(&fixture, cx);
    let dir = write_both_games(&fixture);
    let Some(input) = poe1_dir_input(&tab, cx) else {
        return;
    };
    input.update(cx, |input, cx| {
        input.set_text(format!("  {}  ", dir.display()), cx);
    });
    tab.update(cx, |tab, cx| tab.load_data(Game::Poe1, cx));
    cx.run_until_parked();
    assert_eq!(notice(&store, cx), "Loaded PoE 1 game data.");
    let remembered = store.read_with(cx, |store, _| {
        store
            .status()
            .and_then(|status| status.poe1_data_dir.clone())
    });
    assert_eq!(remembered, Some(dir.display().to_string()));
}
