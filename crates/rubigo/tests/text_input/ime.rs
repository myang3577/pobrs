//! IME composition: marked text and the candidate window position.

use gpui::{Bounds, EntityInputHandler, TestAppContext, point, px, size};

use super::open;

#[gpui::test]
fn ime_commit_replaces_the_marked_text(cx: &mut TestAppContext) {
    let (_, input, cx) = open(cx);

    cx.simulate_input("a");
    input.update_in(cx, |input, window, cx| {
        input.replace_and_mark_text_in_range(None, "k", None, window, cx);
        input.replace_and_mark_text_in_range(None, "か", Some(1..1), window, cx);
        assert_eq!(input.text().as_ref(), "aか");
        assert_eq!(input.marked_text_range(window, cx), Some(1..2));
        input.replace_text_in_range(None, "化", window, cx);
        assert_eq!(input.text().as_ref(), "a化");
        assert_eq!(input.marked_text_range(window, cx), None);
    });
}

#[gpui::test]
fn ime_bounds_follow_the_composed_text_before_the_next_paint(cx: &mut TestAppContext) {
    let (_, input, cx) = open(cx);
    let field = Bounds::new(point(px(10.), px(20.)), size(px(100.), px(24.)));

    // The last paint showed an empty field, so the composed text is not shaped yet.
    input.update_in(cx, |input, window, cx| {
        input.replace_and_mark_text_in_range(None, "ka", Some(2..2), window, cx);
        let marked = input.bounds_for_range(0..2, field, window, cx);
        assert_eq!(marked.map(|marked| marked.origin), Some(field.origin));
        assert!(marked.is_some_and(|marked| marked.size.width > px(0.)));
        assert_eq!(
            marked.map(|marked| marked.size.height),
            Some(field.size.height)
        );
    });
}
