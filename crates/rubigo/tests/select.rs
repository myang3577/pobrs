//! Interaction tests for the [`Select`] drop-down control.

use gpui::{
    AppContext, Context, Entity, Focusable, IntoElement, Modifiers, Render, Subscription,
    TestAppContext, VisualTestContext, Window, div, point, prelude::*, px,
};
use rubigo::{Select, SelectEntry, SelectEvent, SelectOption};

struct Harness {
    standard: Entity<Select>,
    filterable: Entity<Select>,
    disabled: Entity<Select>,
    events: Vec<SelectEvent>,
    _subs: Vec<Subscription>,
}

impl Harness {
    fn new(cx: &mut Context<Self>) -> Self {
        let entries = vec![
            SelectEntry::heading("Group A"),
            SelectEntry::Option(SelectOption::new("Alpha").tooltip("First letter")),
            SelectEntry::disabled_option("Blocked"),
            SelectEntry::separator(),
            SelectEntry::option("Bravo"),
            SelectEntry::option("Charlie"),
        ];
        let standard = cx.new(|cx| {
            Select::new("std-select", entries, cx)
                .selected(Some(1))
                .aria_label("Standard")
        });
        // A select with more than 15 options has a filter field.
        let fruits = ["Apple", "Apricot", "Banana", "Cherry", "Cherry Pie"].into_iter();
        let filler = (1..=11).map(|n| format!("Plum {n:02}"));
        let long_entries = fruits
            .map(str::to_owned)
            .chain(filler)
            .map(SelectEntry::option)
            .collect();
        let filterable = cx.new(|cx| {
            Select::new("filter-select", long_entries, cx)
                .selected(Some(0))
                .aria_label("Filterable")
        });
        let disabled = cx.new(|cx| {
            Select::new("disabled-select", vec![SelectEntry::option("Locked")], cx)
                .selected(Some(0))
                .disabled(true)
        });
        let subs = vec![
            cx.subscribe(&standard, |this, _, event, _| this.events.push(*event)),
            cx.subscribe(&filterable, |this, _, event, _| this.events.push(*event)),
        ];
        Self {
            standard,
            filterable,
            disabled,
            events: Vec::new(),
            _subs: subs,
        }
    }
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .w(px(220.))
            .h(px(360.))
            .child(self.standard.clone())
            .child(self.filterable.clone())
            .child(self.disabled.clone())
    }
}

fn setup_select(
    cx: &mut TestAppContext,
    pick: fn(&Harness) -> &Entity<Select>,
) -> (Entity<Harness>, Entity<Select>, &mut VisualTestContext) {
    assert!(cx.update(rubigo::init).is_ok());
    let (view, cx) = cx.add_window_view(|_, cx| Harness::new(cx));
    // Focus-out events need an active window.
    cx.update(|window, _| window.activate_window());
    let target = view.read_with(cx, |v, _| pick(v).clone());
    let handle = target.read_with(cx, Focusable::focus_handle);
    cx.update(|window, cx| window.focus(&handle, cx));
    cx.run_until_parked();
    (view, target, cx)
}

fn assert_closed_and_focused(
    select: &Entity<Select>,
    expected_index: Option<usize>,
    expected_label: &str,
    cx: &mut VisualTestContext,
) {
    let handle = select.read_with(cx, Focusable::focus_handle);
    assert!(!select.read_with(cx, |s, _| s.is_open()));
    assert_eq!(
        select.read_with(cx, |s, _| s.selected_index()),
        expected_index
    );
    assert_eq!(
        select.read_with(cx, |s, _| s.selected_label().map(str::to_owned)),
        Some(expected_label.to_owned())
    );
    assert!(cx.update(|window, _| handle.is_focused(window)));
}

#[gpui::test]
fn keyboard_opens_skips_non_selectable_entries_and_returns_focus(cx: &mut TestAppContext) {
    let (view, standard, cx) = setup_select(cx, |h| &h.standard);

    cx.simulate_keystrokes("down");
    assert!(standard.read_with(cx, |s, _| s.is_open()));

    // Down skips index 2 (disabled) and index 3 (separator), landing on index 4 ("Bravo").
    cx.simulate_keystrokes("down enter");
    assert_closed_and_focused(&standard, Some(4), "Bravo", cx);
    assert!(view.read_with(cx, |v, _| v.events.contains(&SelectEvent::Change(4))));
    assert!(view.read_with(cx, |v, _| v.events.contains(&SelectEvent::Point(Some(4)))));
    assert!(view.read_with(cx, |v, _| v.events.contains(&SelectEvent::Point(None))));
}

#[gpui::test]
fn a_typed_letter_on_the_closed_select_chooses_the_next_match(cx: &mut TestAppContext) {
    let (view, standard, cx) = setup_select(cx, |h| &h.standard);

    // "b" skips the disabled "Blocked" and stays closed, as a native select does.
    cx.simulate_keystrokes("b");
    assert_closed_and_focused(&standard, Some(4), "Bravo", cx);
    assert!(view.read_with(cx, |v, _| v.events.contains(&SelectEvent::Change(4))));
}

#[gpui::test]
fn escape_and_click_outside_close_without_changing_selection(cx: &mut TestAppContext) {
    let (_, standard, cx) = setup_select(cx, |h| &h.standard);

    cx.simulate_keystrokes("enter down escape");
    assert_closed_and_focused(&standard, Some(1), "Alpha", cx);

    // Reopen and click far outside the popover.
    cx.simulate_keystrokes("enter");
    assert!(standard.read_with(cx, |s, _| s.is_open()));
    cx.simulate_click(point(px(300.), px(300.)), Modifiers::default());
    assert_closed_and_focused(&standard, Some(1), "Alpha", cx);
}

#[gpui::test]
fn filterable_select_narrows_options_and_commits_on_enter(cx: &mut TestAppContext) {
    let (_, filterable, cx) = setup_select(cx, |h| &h.filterable);

    cx.simulate_keystrokes("enter");
    assert!(filterable.read_with(cx, |s, _| s.is_open()));

    cx.simulate_input("ban");
    cx.simulate_keystrokes("enter");
    assert_closed_and_focused(&filterable, Some(2), "Banana", cx);

    // Escape from the filter box cancels without changing selection and restores trigger focus.
    cx.simulate_keystrokes("enter");
    cx.simulate_input("cher");
    cx.simulate_keystrokes("escape");
    assert_closed_and_focused(&filterable, Some(2), "Banana", cx);
}

#[gpui::test]
fn filter_field_reads_the_search_syntax(cx: &mut TestAppContext) {
    let (_, filterable, cx) = setup_select(cx, |h| &h.filterable);

    // "-a" excludes Apple, Apricot, and Banana; the group then needs "pie" or "plum 11".
    cx.simulate_keystrokes("enter");
    cx.simulate_input("(pie|\"plum 11\") -a");
    cx.simulate_keystrokes("down enter");
    assert_closed_and_focused(&filterable, Some(15), "Plum 11", cx);
}

#[gpui::test]
fn a_short_select_has_no_filter_field(cx: &mut TestAppContext) {
    let (_, standard, cx) = setup_select(cx, |h| &h.standard);

    // Type-to-find moves the highlight in the open list of a short select.
    cx.simulate_keystrokes("enter c enter");
    assert_closed_and_focused(&standard, Some(5), "Charlie", cx);
}

#[gpui::test]
fn filters_a_short_list_by_text_that_is_not_in_the_label(cx: &mut TestAppContext) {
    let (_, select, cx) = setup_select(cx, |h| &h.standard);
    let mut option = SelectOption::new("Ruby Charm");
    option.search_text = Some("Grants immunity to Ignite".into());
    select.update(cx, |select, cx| {
        select.set_entries(
            vec![
                SelectEntry::option("Sapphire Charm"),
                SelectEntry::Option(option),
            ],
            cx,
        );
        select.set_selected(Some(0), cx);
    });
    cx.simulate_keystrokes("enter");
    cx.simulate_input("ruby ignite");
    cx.simulate_keystrokes("enter");
    assert_closed_and_focused(&select, Some(1), "Ruby Charm", cx);
}

#[gpui::test]
fn space_in_filter_field_types_a_space(cx: &mut TestAppContext) {
    let (_, filterable, cx) = setup_select(cx, |h| &h.filterable);

    cx.simulate_keystrokes("enter c h e r r y space");
    assert!(filterable.read_with(cx, |s, _| s.is_open()));
    assert_eq!(filterable.read_with(cx, |s, _| s.selected_index()), Some(0));

    // "cherry p" matches only "Cherry Pie", so the space is part of the filter text.
    cx.simulate_keystrokes("p enter");
    assert_closed_and_focused(&filterable, Some(4), "Cherry Pie", cx);
}

#[gpui::test]
fn click_in_filter_popover_keeps_filter_focused(cx: &mut TestAppContext) {
    let (_, filterable, cx) = setup_select(cx, |h| &h.filterable);

    cx.simulate_keystrokes("enter z z z");
    // The "No matches" row of the popover, below the filter field.
    cx.simulate_click(point(px(50.), px(104.)), Modifiers::default());
    assert!(filterable.read_with(cx, |s, _| s.is_open()));

    cx.simulate_keystrokes("backspace backspace backspace down enter");
    assert_closed_and_focused(&filterable, Some(1), "Apricot", cx);
}

#[gpui::test]
fn tab_closes_popover_and_moves_focus(cx: &mut TestAppContext) {
    let (view, standard, cx) = setup_select(cx, |h| &h.standard);
    let filterable = view.read_with(cx, |v, _| v.filterable.clone());

    cx.simulate_keystrokes("enter down tab");
    assert_closed_and_focused(&filterable, Some(0), "Apple", cx);
    assert!(!standard.read_with(cx, |s, _| s.is_open()));
    assert_eq!(standard.read_with(cx, |s, _| s.selected_index()), Some(1));

    // Shift-Tab from the filter field closes the popover and focuses the previous control.
    cx.simulate_keystrokes("enter b shift-tab");
    assert_closed_and_focused(&standard, Some(1), "Alpha", cx);
    assert!(!filterable.read_with(cx, |s, _| s.is_open()));

    // Tab from the filter field of the last control wraps to the first control.
    cx.simulate_keystrokes("tab enter tab");
    assert_closed_and_focused(&standard, Some(1), "Alpha", cx);
    assert!(!filterable.read_with(cx, |s, _| s.is_open()));
    assert_eq!(filterable.read_with(cx, |s, _| s.selected_index()), Some(0));
}

#[gpui::test]
fn focus_moving_out_closes_popover(cx: &mut TestAppContext) {
    let (view, standard, cx) = setup_select(cx, |h| &h.standard);
    let filterable = view.read_with(cx, |v, _| v.filterable.clone());

    cx.simulate_keystrokes("enter");
    let other = filterable.read_with(cx, Focusable::focus_handle);
    cx.update(|window, cx| window.focus(&other, cx));
    cx.run_until_parked();

    assert!(!standard.read_with(cx, |s, _| s.is_open()));
    assert!(cx.update(|window, _| other.is_focused(window)));
}

#[gpui::test]
fn disabled_select_ignores_clicks(cx: &mut TestAppContext) {
    let (_, disabled, cx) = setup_select(cx, |h| &h.disabled);

    cx.simulate_click(point(px(50.), px(80.)), Modifiers::default());
    assert!(!disabled.read_with(cx, |s, _| s.is_open()));
}
