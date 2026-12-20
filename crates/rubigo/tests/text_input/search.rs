//! The search field: its placeholder and the tooltip with the search syntax.

use std::time::Duration;

use gpui::{
    AppContext, Context, Entity, IntoElement, Modifiers, Render, TestAppContext, Window, div,
    prelude::*, px,
};
use rubigo::TextInput;

struct SearchForm {
    search: Entity<TextInput>,
}

impl Render for SearchForm {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p(px(40.)).child(
            div()
                .id("search-form")
                .debug_selector(|| "search-form".to_owned())
                .w(px(160.))
                .child(self.search.clone()),
        )
    }
}

#[gpui::test]
fn the_search_field_shows_the_search_syntax_while_the_pointer_rests_on_it(cx: &mut TestAppContext) {
    assert!(cx.update(rubigo::init).is_ok());
    let (_, cx) = cx.add_window_view(|window, cx| SearchForm {
        search: cx.new(|cx| TextInput::search(window, cx)),
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let tooltip = format!("tooltip-{}", pob_format::search::SYNTAX_HELP);
    let tooltip: &'static str = Box::leak(tooltip.into_boxed_str());
    let field = cx.debug_bounds("search-form");
    assert!(field.is_some(), "the search field shows");
    if let Some(field) = field {
        cx.simulate_mouse_move(field.center(), None, Modifiers::none());
    }
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    assert!(cx.debug_bounds(tooltip).is_some());
}
