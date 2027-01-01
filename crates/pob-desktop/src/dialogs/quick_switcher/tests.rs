//! Tests for the rows of the database, which load while the switcher is open.

use std::sync::Arc;

use gpui::{Entity, TestAppContext, VisualTestContext};
use pob_core::Game;
use pob_session::database::EntryArt;

use super::QuickSwitcher;
use super::rows::is_database;
use crate::tabs::test_shell::{TestShell, open_test_shell};

/// The quick switcher of a new shell, with the text `search`.
fn open_switcher<'a>(
    name: &str,
    search: &str,
    cx: &'a mut TestAppContext,
) -> Option<(TestShell<'a>, Entity<QuickSwitcher>)> {
    let shell = open_test_shell(name, (1280., 900.), cx)?;
    shell.cx.simulate_keystrokes("secondary-k");
    shell.cx.run_until_parked();
    shell.cx.simulate_input(search);
    shell.cx.run_until_parked();
    let switcher = shell.app.read_with(shell.cx, |app, _| app.quick_switcher());
    assert!(switcher.is_some(), "the switcher is open");
    Some((shell, switcher?))
}

#[gpui::test]
fn the_rows_of_the_database_keep_the_row_that_the_user_chose(cx: &mut TestAppContext) {
    let Some((shell, switcher)) = open_switcher("switcher_late_rows", "sa", cx) else {
        return;
    };
    let selected = |cx: &mut VisualTestContext| {
        switcher.read_with(cx, |switcher, cx| switcher.list.read(cx).selected_index())
    };
    let load = |cx: &mut VisualTestContext| {
        switcher.update(cx, |switcher, cx| {
            switcher.rows.retain(|row| !is_database(row));
            switcher.load_database(cx);
        });
        cx.run_until_parked();
    };
    let first = selected(shell.cx);
    shell.cx.simulate_keystrokes("down");
    let second = selected(shell.cx);
    assert_ne!(first, second);
    load(shell.cx);
    assert_eq!(selected(shell.cx), second);
    shell.cx.simulate_keystrokes("up");
    load(shell.cx);
    assert_eq!(selected(shell.cx), first);
}

#[gpui::test]
fn the_rows_of_the_database_follow_the_active_game(cx: &mut TestAppContext) {
    let Some((shell, switcher)) = open_switcher("switcher_game_rows", "", cx) else {
        return;
    };
    let games = |cx: &mut VisualTestContext| {
        switcher.read_with(cx, |switcher, _| {
            let rows = switcher.rows.iter().filter(|row| is_database(row));
            let mut games: Vec<String> = rows
                .filter_map(|row| Some(row.key.split(':').nth(1)?.to_owned()))
                .collect();
            games.dedup();
            games
        })
    };
    assert_eq!(games(shell.cx), ["Poe1"]);
    shell
        .session
        .update(shell.cx, |session, cx| session.switch_game(Game::Poe2, cx));
    shell.cx.run_until_parked();
    assert_eq!(games(shell.cx), ["Poe2"]);
}

#[gpui::test]
fn the_pictures_load_after_the_rows(cx: &mut TestAppContext) {
    let Some((shell, switcher)) = open_switcher("switcher_pictures", "", cx) else {
        return;
    };
    let key = switcher.update(shell.cx, |switcher, cx| {
        let row = &mut switcher.rows[0];
        row.art = Some(Arc::new(EntryArt::TreeIcon("brute".to_owned())));
        let key = row.key.clone();
        switcher.load_database(cx);
        assert!(!switcher.icons.borrow().contains_key(&key));
        key
    });
    shell.cx.run_until_parked();
    switcher.read_with(shell.cx, |switcher, _| {
        assert!(switcher.icons.borrow().contains_key(&key));
    });
}
