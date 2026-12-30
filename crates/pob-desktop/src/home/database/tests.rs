//! Tests for the Database page: a unique belt, its base with a prefix and a suffix, a notable,
//! and a small passive. The `PoE` 2 data has a gem and the passive for its additional quality
//! effect.

mod quality;

use gpui::{Bounds, Entity, Pixels, TestAppContext, VisualTestContext, point, px, size};
use pob_core::Game;
use pob_data_gen::game_data::AffinityDef;
use pob_fixtures::{DesktopFixture, complete_game_data, desktop_tree, item_base};
use pob_session::database::{DatabaseCategory, EntryFilter, EntryId};
use serde_json::json;

use super::details::DetailsState;
use super::viewed::VIEW_TIME;
use super::{Catalog, DatabasePage};
use crate::atlas::tests::{click, settle};
use crate::tabs::test_support::open_shell;
use crate::{DesktopApp, SessionController};

pub(super) struct PageTest<'a> {
    _fixture: DesktopFixture,
    session: Entity<SessionController>,
    pub(super) page: Entity<DatabasePage>,
    pub(super) cx: &'a mut VisualTestContext,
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

/// Opens the Database page with the list of the gems. A failure fails the test: callers return
/// early on `None` only because the lints forbid `expect`.
fn open_page<'a>(label: &str, cx: &'a mut TestAppContext) -> Option<PageTest<'a>> {
    let test = open_overview(label, cx)?;
    click(test.cx, "database-all-Gems");
    Some(test)
}

/// Opens the Database page, as in [`open_page`], with its overview.
pub(super) fn open_overview<'a>(label: &str, cx: &'a mut TestAppContext) -> Option<PageTest<'a>> {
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
        let is_prefix = id.starts_with("Life");
        json!({"id": id, "affix_type": if is_prefix { "prefix" } else { "suffix" },
            "source": "explicit", "affix_name": name, "lines": [line], "level": level,
            "group": if is_prefix { "Life" } else { "Strength" }, "mod_tags": ["life"],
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
            affix("Life2", "Healthy", "+(20-29) to maximum Life", 11),
            affix("Strength1", "of the Brute", "+(8-12) to Strength", 1)],
    })))?;
    let mut tree = desktop_tree(Game::Poe1)?;
    for node in &mut tree.nodes {
        if node.name == "Proxy" {
            node.stats = vec!["+5 to maximum Mana".to_owned()];
        }
    }
    fixture.write_game_data_with_tree("data", &tree, &data)?;
    let mut poe2 = quality::poe2_data()?;
    let affinity = AffinityDef {
        tag: "energy_shield".to_owned(),
        lines: vec!["+50 to maximum Energy Shield".to_owned()],
    };
    let affinities = &mut poe2.affinities;
    affinities.insert("lesser aegis affinity".to_owned(), affinity);
    let mut tree = desktop_tree(Game::Poe2)?;
    for node in &mut tree.nodes {
        if node.name == "Proxy" {
            node.stats = vec!["Gem Quality grants Socketed Skills an additional effect".to_owned()];
        }
    }
    let dir = fixture.write_game_data_with_tree("data", &tree, &poe2)?;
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

fn notable() -> EntryFilter {
    EntryFilter::Kind("Notable".to_owned())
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
    assert_eq!(category, Some(DatabaseCategory::Uniques));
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
    test.page.update_in(test.cx, |page, window, cx| {
        page.open_list(DatabaseCategory::Passives, Some(notable()), window, cx);
    });
    // The unique and the small passive have the word, but the notable does not.
    test.search("maximum");
    test.page.read_with(test.cx, |page, _| {
        let has_match = |category| {
            let mut matches = page.matches.iter();
            matches.any(|(matched, found)| *matched == category && !found.rows.is_empty())
        };
        assert!(has_match(DatabaseCategory::Uniques) && has_match(DatabaseCategory::Passives));
        assert!(page.rows.borrow().is_empty());
    });
    let place = test.page.read_with(test.cx, |page, _| {
        (page.shown.place.category, page.shown.place.filter.clone())
    });
    assert_eq!(place, (Some(DatabaseCategory::Passives), Some(notable())));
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
    // The uniques with this base and the link to the odds come first.
    let affix = "database-affix-2-0";
    let top = |cx: &mut VisualTestContext, name| cx.debug_bounds(name).map(|bounds| bounds.top());
    let card = top(test.cx, "database-card");
    assert!(card.is_some() && card < top(test.cx, "database-section-2"));
    assert_eq!(test.open_affixes(), 0);
    click(test.cx, affix);
    assert_eq!(test.open_affixes(), 1);
    click(test.cx, affix);
    assert_eq!(test.open_affixes(), 0);
}

/// The titles of the prefixes and of the suffixes of the first section.
fn affix_titles(cx: &mut VisualTestContext) -> Option<(Bounds<Pixels>, Bounds<Pixels>)> {
    let prefixes = cx.debug_bounds("database-Prefixes-0");
    prefixes.zip(cx.debug_bounds("database-Suffixes-0"))
}

#[gpui::test]
fn an_item_type_shows_its_prefixes_beside_its_suffixes(cx: &mut TestAppContext) {
    let Some(test) = open_overview("database_modifiers", cx) else {
        return;
    };
    test.cx.simulate_resize(size(px(1440.), px(900.)));
    settle(test.cx);
    click(test.cx, "database-filter-Modifiers-Belt");
    let selected = test.selected().map(|(category, _)| category);
    assert_eq!(selected, Some(DatabaseCategory::Modifiers));
    assert!(affix_titles(test.cx).is_some_and(|(prefixes, suffixes)| {
        prefixes.top() == suffixes.top() && prefixes.right() < suffixes.left()
    }));
    test.cx.simulate_resize(size(px(1000.), px(900.)));
    settle(test.cx);
    assert!(affix_titles(test.cx).is_some_and(|(prefixes, suffixes)| {
        prefixes.bottom() < suffixes.top() && prefixes.left() == suffixes.left()
    }));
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
    click(test.cx, "database-all-Passives");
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
fn the_overview_opens_the_affinities(cx: &mut TestAppContext) {
    let Some(mut test) = open_overview("database_affinities", cx) else {
        return;
    };
    test.switch_game(Game::Poe2);
    click(test.cx, "rail-item-database");
    // The affinities have no uniques and no base items of their own.
    assert!(
        test.cx
            .debug_bounds("database-filter-Bases-Affinity")
            .is_none()
    );
    click(test.cx, "database-filter-Modifiers-Affinity");
    let affinity = Some((
        DatabaseCategory::Modifiers,
        "lesser aegis affinity".to_owned(),
    ));
    assert_eq!(test.selected(), affinity);
    assert!(test.cx.debug_bounds("database-text-card").is_some());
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
    // Back returns to the place that showed before the quick switcher.
    click(cx, "database-back");
    let selected = app.read_with(cx, |app, cx| app.database_page()?.read(cx).selected_id());
    assert_eq!(selected, entry(DatabaseCategory::Bases, ", Leather Belt"));
}

#[gpui::test]
fn the_overview_opens_a_type_and_the_rail_returns_to_it(cx: &mut TestAppContext) {
    let Some(test) = open_overview("database_overview", cx) else {
        return;
    };
    let place = |cx: &mut VisualTestContext| {
        let read = |page: &DatabasePage, _: &gpui::App| {
            (page.shown.place.category, page.shown.place.filter.clone())
        };
        test.page.read_with(cx, read)
    };
    assert_eq!(place(test.cx), (None, None));
    click(test.cx, "database-filter-Uniques-Belt");
    let belts = Some(EntryFilter::Kind("Belt".to_owned()));
    assert_eq!(place(test.cx), (Some(DatabaseCategory::Uniques), belts));
    // The search has the focus, so the user can type at once.
    test.cx.simulate_input("headh");
    settle(test.cx);
    assert_eq!(
        test.page.read_with(test.cx, DatabasePage::search_text),
        "headh"
    );
    click(test.cx, "rail-item-database");
    assert_eq!(place(test.cx), (None, None));
    assert_eq!(test.page.read_with(test.cx, DatabasePage::search_text), "");
    click(test.cx, "database-all-Bases");
    click(test.cx, "database-overview");
    assert_eq!(place(test.cx), (None, None));
}

#[gpui::test]
fn the_overview_finds_entries_of_every_category(cx: &mut TestAppContext) {
    let Some(test) = open_overview("database_results", cx) else {
        return;
    };
    test.cx.simulate_input("leather belt");
    settle(test.cx);
    let categories = test.page.read_with(test.cx, |page, _| {
        let results = page.results().into_iter();
        results.map(|(rows, _)| rows.category).collect::<Vec<_>>()
    });
    // The base has the name. The unique and the modifiers only have it in their text.
    assert_eq!(
        categories,
        [
            DatabaseCategory::Bases,
            DatabaseCategory::Uniques,
            DatabaseCategory::Modifiers
        ]
    );
    test.cx.simulate_keystrokes("enter");
    settle(test.cx);
    assert_eq!(
        test.selected(),
        Some((DatabaseCategory::Bases, ", Leather Belt".to_owned()))
    );
    click(test.cx, "database-back");
    click(test.cx, "database-result-Uniques-0");
    assert_eq!(
        test.selected().map(|(category, _)| category),
        Some(DatabaseCategory::Uniques)
    );
    // The keys of the page work after a click on a button that went away.
    test.cx.simulate_input("h");
    let search = |test: &PageTest<'_>| test.page.read_with(test.cx, DatabasePage::search_text);
    assert_eq!(search(&test), "h");
    click(test.cx, "database-back");
    assert_eq!(search(&test), "leather belt");
    test.cx.simulate_keystrokes("enter");
    settle(test.cx);
    assert_eq!(
        test.selected().map(|(category, _)| category),
        Some(DatabaseCategory::Bases)
    );
}

#[gpui::test]
fn a_search_shows_the_overview_from_its_top(cx: &mut TestAppContext) {
    let Some(mut test) = open_overview("database_scroll", cx) else {
        return;
    };
    test.cx.simulate_resize(size(px(1280.), px(200.)));
    settle(test.cx);
    let offset = |test: &PageTest<'_>| {
        let read = |page: &DatabasePage, _: &gpui::App| page.overview_scroll.offset().y;
        test.page.read_with(test.cx, read)
    };
    test.search("leather");
    test.page.update(test.cx, |page, cx| {
        page.overview_scroll.set_offset(point(px(0.), px(-20.)));
        cx.notify();
    });
    settle(test.cx);
    assert_eq!(offset(&test), px(-20.));
    test.search("leather belt");
    assert_eq!(offset(&test), px(0.));
}

#[gpui::test]
fn the_overview_shows_the_entries_that_the_user_viewed(cx: &mut TestAppContext) {
    let Some(mut test) = open_overview("database_viewed", cx) else {
        return;
    };
    let viewed = |test: &PageTest<'_>| {
        test.page.read_with(test.cx, |page, _| {
            let keys = page.viewed.iter().map(|id| id.key.clone());
            keys.collect::<Vec<_>>()
        })
    };
    // The first entry of a list shows without a choice of the user.
    click(test.cx, "database-all-Passives");
    test.cx.executor().advance_clock(VIEW_TIME);
    settle(test.cx);
    click(test.cx, "database-overview");
    settle(test.cx);
    assert_eq!(viewed(&test), [] as [&str; 0]);

    // The user leaves these entries before the time of a view.
    click(test.cx, "database-all-Passives");
    click(test.cx, "database-row-1");
    click(test.cx, "database-category-Bases");
    test.cx.executor().advance_clock(VIEW_TIME);
    click(test.cx, "database-category-Passives");
    click(test.cx, "database-row-1");
    click(test.cx, "rail-item-build");
    test.cx.executor().advance_clock(VIEW_TIME);
    click(test.cx, "rail-item-database");
    click(test.cx, "database-overview");
    assert_eq!(viewed(&test), [] as [&str; 0]);

    test.search("headh");
    click(test.cx, "database-result-Uniques-0");
    test.cx.executor().advance_clock(VIEW_TIME);
    settle(test.cx);
    click(test.cx, "database-link-0");
    // The return to the overview does not wait for the time of a view.
    click(test.cx, "database-overview");
    settle(test.cx);
    assert_eq!(
        viewed(&test),
        [", Leather Belt", "Headhunter, Leather Belt"]
    );
    click(test.cx, "database-viewed-1");
    assert_eq!(
        test.selected().map(|(category, _)| category),
        Some(DatabaseCategory::Uniques)
    );
}
