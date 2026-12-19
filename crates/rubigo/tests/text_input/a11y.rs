//! The accessible name, value, and text runs of the input.

use gpui::{TestAppContext, VisualTestContext};

use super::{inputs, open};

fn a11y_tree(cx: &mut VisualTestContext) -> String {
    assert!(cx.refresh().is_ok());
    cx.update(|window, _| window.debug_a11y_tree_json())
        .unwrap_or_default()
}

#[gpui::test]
fn aria_label_names_the_input_before_the_placeholder(cx: &mut TestAppContext) {
    let (form, first, cx) = open(cx);
    let second = inputs(&form, cx).swap_remove(1);
    cx.simulate_accessibility_activation();
    first.update(cx, |input, cx| input.set_placeholder("84", cx));
    second.update(cx, |input, cx| input.set_placeholder("Search", cx));
    assert!(a11y_tree(cx).contains("\"label\": \"84\""));

    first.update(cx, |input, cx| input.set_aria_label("Enemy level", cx));
    let tree = a11y_tree(cx);
    assert!(tree.contains("\"label\": \"Enemy level\""));
    assert!(!tree.contains("\"label\": \"84\""));
    assert!(tree.contains("\"label\": \"Search\""));
}

#[gpui::test]
fn the_input_exposes_its_text_and_caret(cx: &mut TestAppContext) {
    let (_, first, cx) = open(cx);
    cx.simulate_accessibility_activation();
    first.update(cx, |input, cx| input.set_text("Life", cx));
    let tree = a11y_tree(cx);
    assert_eq!(
        tree.matches("\"value\": \"Life\"").count(),
        2,
        "the input and its text run hold the text: {tree}"
    );
    assert!(tree.contains("\"role\": \"TextRun\""));
}
