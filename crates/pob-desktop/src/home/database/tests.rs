//! Tests for the Database page: a unique belt, its base with one prefix, a notable, and a small
//! passive.

use gpui::{Entity, TestAppContext, VisualTestContext, px, size};
use pob_core::Game;
use pob_fixtures::{
    DesktopFixture, complete_game_data, desktop_game_data, desktop_tree, item_base,
};
use pob_session::database::{DatabaseCategory, EntryId};
use serde_json::json;

use super::details::DetailsState;
use super::{Catalog, DatabasePage};
use crate::atlas::tests::{click, settle};
use crate::tabs::test_support::open_shell;
use crate::{DesktopApp, SessionController};

struct PageTest<'a> {
    _fixture: DesktopFixture,
    session: Entity<SessionController>,
    page: Entity<DatabasePage>,
    cx: &'a mut VisualTestContext,
}

impl PageTest<'_> {
    /// The category and the key of the selected entry.
    fn selected(&self) -> Option<(DatabaseCategory, String)> {
        self.page.read_with(self.cx, |page, _| {
            page.selected_id().map(|id| (id.category, id.key))
        })
    }

    /// The number of modifiers whose tiers show.
    fn open_affixes(&self) -> usize {
        self.page
            .read_with(self.cx, |page, _| match &page.details.state {
                DetailsState::Ready(view) => view.open_affixes.len(),
                DetailsState::Empty | DetailsState::Failed(_) => 0,
            })
    }

    fn search(&mut self, text: &str) {
        self.page.update_in(self.cx, |page, window, cx| {
            page.search_for(text.to_owned(), window, cx);
        });
        settle(self.cx);
    }

    fn switch_game(&mut self, game: Game) {
        self.session
            .update(self.cx, |session, cx| session.switch_game(game, cx));
        settle(self.cx);
    }
}

/// The app with the test entries, before the Database page opens.
struct AppTest<'a> {
    fixture: DesktopFixture,
    app: Entity<DesktopApp>,
    session: Entity<SessionController>,
    cx: &'a mut VisualTestContext,
}

/// Opens the Database page. A failure fails the test: callers return early on `None` only because
/// the lints forbid `expect`.
fn open_page<'a>(label: &str, cx: &'a mut TestAppContext) -> Option<PageTest<'a>> {
    let AppTest {
        fixture,
        app,
        session,
        cx,
    } = open_app(label, cx)?;
    click(cx, "rail-item-database");
    let page = app.read_with(cx, |app, _| app.database_page().cloned());
    assert!(page.is_some(), "the page is open");
    Some(PageTest {
        _fixture: fixture,
        session,
        page: page?,
        cx,
    })
}

/// Opens the app. A failure fails the test, as in [`open_page`].
fn open_app<'a>(label: &str, cx: &'a mut TestAppContext) -> Option<AppTest<'a>> {
    let test = try_open_app(label, cx);
    assert!(test.is_ok(), "open the app: {:?}", test.err());
    test.ok()
}

fn try_open_app<'a>(
    label: &str,
    cx: &'a mut TestAppContext,
) -> Result<AppTest<'a>, Box<dyn std::error::Error>> {
    let fixture = DesktopFixture::new(label)?;
    let affix = |id: &str, name: &str, line: &str, level: u32| {
        json!({"id": id, "affix_type": "prefix", "source": "explicit", "affix_name": name,
            "lines": [line], "level": level, "group": "Life", "mod_tags": ["life"],
            "weight_keys": ["belt", "default"], "weight_vals": [1000, 0]})
    };
    let data = serde_json::from_value(complete_game_data(json!({
        "timeless_index": {"size": 0, "size_notable": 0, "local_to_global": [],
            "nodes": [{"id": 1, "index": 0, "size": 0}]},
        "game": "poe1", "upstream_commit": "test",
        "bases": [item_base("Leather Belt", "Belt", &["belt", "default"])],
        "uniques": [{"name": "Headhunter", "base_name": "Leather Belt", "item_type": "Belt",
            "raw": "Rarity: UNIQUE\nHeadhunter\nLeather Belt\n--------\n+50 to maximum Life",
            "league": null, "source": null,
            "req_level": 40, "req_str": 0, "req_dex": 0, "req_int": 0}],
        "item_affixes": [affix("Life1", "Hale", "+(10-19) to maximum Life", 1),
            affix("Life2", "Healthy", "+(20-29) to maximum Life", 11)],
    })))?;
    let mut tree = desktop_tree(Game::Poe1)?;
    for node in &mut tree.nodes {
        if node.name == "Proxy" {
            node.stats = vec!["+5 to maximum Mana".to_owned()];
        }
    }
    fixture.write_game_data_with_tree("data", &tree, &data)?;
    let dir = fixture.write_game_data_with_tree(
        "data",
        &desktop_tree(Game::Poe2)?,
        &desktop_game_data(Game::Poe2)?,
    )?;
    let (app, session, cx) = open_shell(&fixture, dir, cx);
    cx.simulate_resize(size(px(1280.), px(900.)));
    session.update(cx, |session, cx| session.new_build(Game::Poe1, cx));
    settle(cx);
    Ok(AppTest {
        fixture,
        app,
        session,
        cx,
    })
}

#[gpui::test]
fn a_search_shows_the_first_category_with_a_match(cx: &mut TestAppContext) {
    let Some(mut test) = open_page("database_match", cx) else {
        return;
    };
    test.search("headh");
    let unique = Some((
        DatabaseCategory::Uniques,
        "Headhunter, Leather Belt".to_owned(),
    ));
    assert_eq!(test.selected(), unique);
    // A search without a match in any category stays in the category.
    test.search("no such thing");
    let category = test
        .page
        .read_with(test.cx, |page, _| page.shown.place.category);
    assert_eq!(category, DatabaseCategory::Uniques);
    assert_eq!(test.selected(), None);
}

#[gpui::test]
fn a_search_selects_its_first_match_and_keeps_it_afterwards(cx: &mut TestAppContext) {
    let Some(mut test) = open_page("database_first", cx) else {
        return;
    };
    let name = |test: &PageTest<'_>| {
        test.page.read_with(test.cx, |page, _| {
            let row = page.selected_id().and_then(|id| page.row(&id));
            row.map(|row| row.entry.name.clone())
        })
    };
    click(test.cx, "database-category-Passives");
    click(test.cx, "database-row-1");
    assert_eq!(name(&test).as_deref(), Some("Proxy"));
    // Both have the letter in their text, and only the notable has it in its name.
    test.search("t");
    assert_eq!(name(&test).as_deref(), Some("Brute"));
    test.search("maximum");
    test.search("");
    assert_eq!(name(&test).as_deref(), Some("Proxy"));
}

#[gpui::test]
fn a_type_filter_does_not_send_the_search_to_another_category(cx: &mut TestAppContext) {
    let Some(mut test) = open_page("database_filter", cx) else {
        return;
    };
    click(test.cx, "database-category-Passives");
    test.page.update_in(test.cx, |page, window, cx| {
        page.shown.place.group = Some("Notable".to_owned());
        page.show_place(window, cx);
    });
    // The unique and the small passive have the word, but the notable does not.
    test.search("maximum");
    test.page.read_with(test.cx, |page, _| {
        let has_match = |category| {
            let mut counts = page.counts.iter();
            counts.any(|(counted, count)| *counted == category && *count > 0)
        };
        assert!(has_match(DatabaseCategory::Uniques) && has_match(DatabaseCategory::Passives));
        assert!(page.rows.borrow().is_empty());
    });
    let place = test.page.read_with(test.cx, |page, _| {
        (page.shown.place.category, page.shown.place.group.clone())
    });
    assert_eq!(
        place,
        (DatabaseCategory::Passives, Some("Notable".to_owned()))
    );
}

#[gpui::test]
fn a_search_from_before_the_load_shows_its_match(cx: &mut TestAppContext) {
    let Some(test) = open_page("database_early", cx) else {
        return;
    };
    test.page.update_in(test.cx, |page, window, cx| {
        page.shown.catalog = Catalog::Loading(None);
        page.search_for("headh".to_owned(), window, cx);
        assert_eq!(page.selected_id(), None);
        page.load(window, cx);
    });
    settle(test.cx);
    assert_eq!(
        test.selected().map(|(category, _)| category),
        Some(DatabaseCategory::Uniques)
    );
}

#[gpui::test]
fn a_link_opens_its_entry_and_back_returns_to_the_search(cx: &mut TestAppContext) {
    let Some(mut test) = open_page("database_link", cx) else {
        return;
    };
    test.search("headh");
    let unique = test.selected();
    assert!(test.cx.debug_bounds("database-back").is_none());
    click(test.cx, "database-link-0");
    let base = test.selected();
    assert_eq!(
        base.map(|(category, _)| category),
        Some(DatabaseCategory::Bases)
    );
    click(test.cx, "database-back");
    assert_eq!(test.selected(), unique);
    let search = test.page.read_with(test.cx, DatabasePage::search_text);
    assert_eq!(search, "headh");
}

#[gpui::test]
fn a_click_on_a_modifier_opens_and_closes_its_tiers(cx: &mut TestAppContext) {
    let Some(mut test) = open_page("database_tiers", cx) else {
        return;
    };
    test.search("leather");
    click(test.cx, "database-category-Bases");
    // The first section lists the uniques with this base.
    let affix = "database-affix-1-0";
    assert_eq!(test.open_affixes(), 0);
    click(test.cx, affix);
    assert_eq!(test.open_affixes(), 1);
    click(test.cx, affix);
    assert_eq!(test.open_affixes(), 0);
}

#[gpui::test]
fn each_game_keeps_its_place(cx: &mut TestAppContext) {
    let Some(mut test) = open_page("database_games", cx) else {
        return;
    };
    test.search("headh");
    let unique = test.selected();
    test.switch_game(Game::Poe2);
    // The window shows the page that the user had open in PoE 2.
    click(test.cx, "rail-item-database");
    click(test.cx, "database-category-Passives");
    let passive = test.selected();
    assert_eq!(
        passive.as_ref().map(|(category, _)| *category),
        Some(DatabaseCategory::Passives)
    );
    let search = |test: &PageTest<'_>| test.page.read_with(test.cx, DatabasePage::search_text);
    assert_eq!(search(&test), "");
    test.switch_game(Game::Poe1);
    assert_eq!(test.selected(), unique);
    assert_eq!(search(&test), "headh");
    test.switch_game(Game::Poe2);
    assert_eq!(test.selected(), passive);
}

#[gpui::test]
fn the_quick_switcher_opens_an_entry(cx: &mut TestAppContext) {
    let Some(AppTest {
        fixture: _fixture,
        app,
        cx,
        ..
    }) = open_app("database_switcher", cx)
    else {
        return;
    };
    let find = |text: &str, cx: &mut VisualTestContext| {
        cx.simulate_keystrokes("secondary-k");
        settle(cx);
        cx.simulate_input(text);
        settle(cx);
        cx.simulate_keystrokes("enter");
        settle(cx);
        app.read_with(cx, |app, cx| {
            let page = app.database_page()?.read(cx);
            matches!(page.details.state, DetailsState::Ready(_)).then(|| page.selected_id())?
        })
    };
    let entry = |category, key: &str| {
        let key = key.to_owned();
        Some(EntryId { category, key })
    };
    // The page opens for the first time, so its entries load after the entry opened.
    assert_eq!(
        find("leather belt", cx),
        entry(DatabaseCategory::Bases, ", Leather Belt")
    );
    assert_eq!(
        find("hedhunter", cx),
        entry(DatabaseCategory::Uniques, "Headhunter, Leather Belt")
    );
}
