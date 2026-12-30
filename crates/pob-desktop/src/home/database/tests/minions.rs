//! The minion and skill panels in the Database.

use super::*;

#[gpui::test]
fn a_tattoo_shows_its_triggered_skill(cx: &mut TestAppContext) {
    let Some(mut test) = open_page("database_tattoo", cx) else {
        return;
    };
    test.search("loyalty tattoo");
    assert!(test.cx.debug_bounds("database-skills").is_some());
}

#[gpui::test]
fn the_minion_panel_follows_the_level_field(cx: &mut TestAppContext) {
    let app = levels::open_gem_app("database_minions", cx);
    assert!(app.is_ok(), "open app: {:?}", app.err());
    let Ok(test) = app else {
        return;
    };
    let cx = test.cx;
    click(cx, "rail-item-database");
    click(cx, "database-all-Gems");
    assert!(cx.debug_bounds("database-minions").is_none());
    click(cx, "database-row-1");
    let page = test
        .app
        .read_with(cx, |app, _| app.database_page().cloned());
    let level = |cx: &mut VisualTestContext| {
        page.as_ref()?.read_with(cx, |page, _| {
            let gem = page.entry()?.gem.as_ref()?;
            Some(gem.minions.first()?.level)
        })
    };
    assert_eq!(level(cx), Some(2));
    let field = cx.debug_bounds("database-gem-level");
    assert!(field.is_some());
    if let Some(field) = field {
        cx.simulate_click(
            point(field.left() + px(10.), field.center().y),
            gpui::Modifiers::default(),
        );
        cx.simulate_keystrokes("down");
        settle(cx);
    }
    assert_eq!(level(cx), Some(1));
    for width in [1440., 1000.] {
        cx.simulate_resize(size(px(width), px(900.)));
        settle(cx);
        let panel = cx.debug_bounds("database-minions");
        assert!(panel.is_some_and(|bounds| bounds.right() <= px(width)));
    }
    click(cx, "database-minions-title");
    let is_open = page.as_ref().and_then(|page| {
        page.read_with(cx, |page, _| {
            Some(page.entry()?.gem.as_ref()?.shows_minions)
        })
    });
    assert_eq!(is_open, Some(false));
}
