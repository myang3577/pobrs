//! The overview of the page.

use pob_data_gen::reference::ReferenceCategory;

use super::*;
use crate::home::database::overview::viewed::VIEW_TIME;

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
    click(test.cx, "database-show-overview");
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
    click(test.cx, "header-back");
    click(test.cx, "database-result-Uniques-0");
    assert_eq!(
        test.selected().map(|(category, _)| category),
        Some(DatabaseCategory::Uniques)
    );
    // The keys of the page work after a click on a button that went away.
    test.cx.simulate_input("h");
    let search = |test: &PageTest<'_>| test.page.read_with(test.cx, DatabasePage::search_text);
    assert_eq!(search(&test), "h");
    click(test.cx, "header-back");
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
    click(test.cx, "database-show-overview");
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
    click(test.cx, "database-show-overview");
    assert_eq!(viewed(&test), [] as [&str; 0]);

    test.search("headh");
    click(test.cx, "database-result-Uniques-0");
    test.cx.executor().advance_clock(VIEW_TIME);
    settle(test.cx);
    click(test.cx, "database-link-0");
    // The return to the overview does not wait for the time of a view.
    click(test.cx, "database-show-overview");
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

/// The overview has a button for each type of item. A league is a filter of the list only.
#[gpui::test]
fn the_league_of_a_unique_is_a_filter_of_the_list(cx: &mut TestAppContext) {
    let Some(test) = open_overview("database_league", cx) else {
        return;
    };
    let belt = test.cx.debug_bounds("database-filter-Uniques-Belt");
    let league = test.cx.debug_bounds("database-filter-Uniques-Anarchy");
    assert!(belt.is_some() && league.is_none());
    click(test.cx, "database-all-Uniques");
    let league = Some(EntryFilter::League("Anarchy".to_owned()));
    test.page.read_with(test.cx, |page, _| {
        assert!(page.filter_choices.contains(&league));
    });
}

#[gpui::test]
fn the_kinds_of_the_fragments_keep_the_order_of_the_data(cx: &mut TestAppContext) {
    let Some(test) = open_overview("database_fragments", cx) else {
        return;
    };
    let fragments = DatabaseCategory::Reference(ReferenceCategory::Fragments);
    let kinds = test.page.read_with(test.cx, |page, _| {
        let rows = page.shown.rows_of(fragments)?;
        let filters = rows.filters.iter();
        Some(
            filters
                .map(|choice| choice.filter.label().into_owned())
                .collect::<Vec<_>>(),
        )
    });
    let expected = ["Uber Fragments", "Scarabs (legacy)"]
        .map(str::to_owned)
        .to_vec();
    assert_eq!(kinds, Some(expected));
}
