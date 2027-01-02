//! The list of the categories at the left side.

use super::*;

#[gpui::test]
fn the_categories_stay_in_view_and_lose_their_names_on_a_narrow_page(cx: &mut TestAppContext) {
    let Some(mut test) = open_overview("database_sidebar", cx) else {
        return;
    };
    let widths = |test: &mut PageTest<'_>, width: f32| {
        test.cx.simulate_resize(size(px(width), px(900.)));
        settle(test.cx);
        let row = test.cx.debug_bounds("database-category-Passives")?;
        Some(row.size.width)
    };
    let wide = widths(&mut test, 1440.);
    click(test.cx, "database-category-Passives");
    let shown = test.selected().map(|(category, _)| category);
    assert_eq!(shown, Some(DatabaseCategory::Passives));
    let narrow = widths(&mut test, 1000.);
    assert!(wide.is_some_and(|width| width > px(150.)), "{wide:?}");
    assert!(narrow.is_some_and(|width| width < px(60.)), "{narrow:?}");
    test.search("life");
    let matches = test.cx.debug_bounds("database-matches-Gems");
    assert!(matches.is_some(), "a narrow page shows the matches");
}
