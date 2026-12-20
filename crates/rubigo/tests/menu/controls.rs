//! Interaction of [`Menu`], [`ContextMenu`] opened by a right click, and the [`TextInput`] menu.

use gpui::{
    AppContext, ClipboardItem, Context, Entity, Focusable, IntoElement, Modifiers, MouseButton,
    MouseDownEvent, Render, TestAppContext, VisualTestContext, Window, div, point, prelude::*, px,
};
use rubigo::{ContextMenu, FocusNext, FocusPrevious, Menu, MenuItem, TextInput};

struct Harness {
    input: Entity<TextInput>,
    read_only: Entity<TextInput>,
    disabled: Entity<TextInput>,
    actions: Vec<&'static str>,
}

impl Harness {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| {
            let mut input = TextInput::new(window, cx);
            input.set_text("hello world", cx);
            input
        });
        let read_only = cx.new(|cx| {
            let mut input = TextInput::new(window, cx).read_only();
            input.set_text("locked", cx);
            input
        });
        let disabled = cx.new(|cx| {
            let mut input = TextInput::new(window, cx);
            input.set_text("off", cx);
            input.set_disabled(true, cx);
            input
        });
        Self {
            input,
            read_only,
            disabled,
            actions: Vec::new(),
        }
    }

    fn build_items(view: &Entity<Self>) -> Vec<MenuItem> {
        let first = view.downgrade();
        let second = view.downgrade();
        vec![
            MenuItem::action("First", move |_, cx| {
                let _ = first.update(cx, |this, _| this.actions.push("first"));
            }),
            MenuItem::action("Disabled", |_, _| {}).disabled(true),
            MenuItem::separator(),
            MenuItem::action("Second", move |_, cx| {
                let _ = second.update(cx, |this, _| this.actions.push("second"));
            }),
        ]
    }
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let menu_entity = entity.clone();
        let ctx_entity = entity;
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .w(px(240.))
            .h(px(300.))
            .on_action(|_: &FocusNext, window, cx| window.focus_next(cx))
            .on_action(|_: &FocusPrevious, window, cx| window.focus_prev(cx))
            .child(
                // y: 0..30
                Menu::new("btn-menu", "Actions", move |_, _| {
                    Self::build_items(&menu_entity)
                })
                .h(px(30.)),
            )
            .child(
                // y: 38..68
                ContextMenu::new(
                    "ctx-target",
                    div().h(px(30.)).w_full().child("Context target"),
                    move |_, _| Self::build_items(&ctx_entity),
                ),
            )
            .child(
                // y: 76..106
                div().h(px(30.)).child(self.input.clone()),
            )
            .child(
                // y: 114..144
                div().h(px(30.)).child(self.read_only.clone()),
            )
            .child(
                // y: 152..182
                div().h(px(30.)).child(self.disabled.clone()),
            )
    }
}

fn mount_menu_harness(cx: &mut TestAppContext) -> (Entity<Harness>, &mut VisualTestContext) {
    assert!(cx.update(rubigo::init).is_ok());
    let (view, cx) = cx.add_window_view(Harness::new);
    // Focus-out events need an active window.
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (view, cx)
}

fn right_click(cx: &mut VisualTestContext, position: gpui::Point<gpui::Pixels>) {
    cx.simulate_event(MouseDownEvent {
        button: MouseButton::Right,
        position,
        modifiers: Modifiers::default(),
        click_count: 1,
        first_mouse: false,
    });
}

#[gpui::test]
fn button_menu_navigates_around_disabled_and_separator_and_restores_focus(cx: &mut TestAppContext) {
    let (view, cx) = mount_menu_harness(cx);

    // Click button menu trigger.
    cx.simulate_click(point(px(40.), px(15.)), Modifiers::default());
    // Down highlights "First"; Down skips disabled and separator to "Second"; Enter runs it.
    cx.simulate_keystrokes("down down enter");
    assert_eq!(view.read_with(cx, |v, _| v.actions.clone()), ["second"]);

    // Focus returned to the button, so pressing Enter reopens the menu with "First" highlighted.
    cx.simulate_keystrokes("enter enter");
    assert_eq!(
        view.read_with(cx, |v, _| v.actions.clone()),
        ["second", "first"]
    );

    // Escape closes without firing any action.
    cx.simulate_keystrokes("enter escape");
    assert_eq!(
        view.read_with(cx, |v, _| v.actions.clone()),
        ["second", "first"]
    );
}

#[gpui::test]
fn context_menu_opens_on_right_click_and_dismisses_on_outside_click(cx: &mut TestAppContext) {
    let (view, cx) = mount_menu_harness(cx);

    right_click(cx, point(px(40.), px(50.)));
    cx.simulate_keystrokes("down enter");
    assert_eq!(view.read_with(cx, |v, _| v.actions.clone()), ["first"]);

    // Open again, click far outside, then press Enter (nothing fires because menu closed).
    right_click(cx, point(px(40.), px(50.)));
    cx.simulate_click(point(px(350.), px(350.)), Modifiers::default());
    cx.simulate_keystrokes("down enter");
    assert_eq!(view.read_with(cx, |v, _| v.actions.clone()), ["first"]);
}

#[gpui::test]
fn text_input_context_menu_runs_edit_commands(cx: &mut TestAppContext) {
    let (view, cx) = mount_menu_harness(cx);
    let input = view.read_with(cx, |v, _| v.input.clone());
    let input_pos = point(px(40.), px(90.));

    // Right-click with no selection: only Select All (and Paste if clipboard has text) is enabled.
    // Pressing End jumps straight to the last enabled item ("Select All").
    right_click(cx, input_pos);
    cx.simulate_keystrokes("end enter");
    assert_eq!(input.read_with(cx, |i, _| i.selection()), 0..11);

    // Focus returned to TextInput after Select All.
    let handle = input.read_with(cx, Focusable::focus_handle);
    assert!(cx.update(|window, _| handle.is_focused(window)));

    // Right-click with full selection: Undo and Redo are disabled with no edit, so the first item
    // is Cut and the second is Copy.
    right_click(cx, input_pos);
    cx.simulate_keystrokes("down down enter");
    assert_eq!(
        cx.read_from_clipboard().and_then(|item| item.text()),
        Some("hello world".to_owned())
    );
    assert_eq!(
        input.read_with(cx, |i, _| i.text().to_string()),
        "hello world"
    );

    // Cut removes the selection and copies it.
    right_click(cx, input_pos);
    cx.simulate_keystrokes("down enter");
    assert_eq!(input.read_with(cx, |i, _| i.text().to_string()), "");

    // Paste inserts the clipboard text. The cut made Undo the first enabled item.
    cx.write_to_clipboard(ClipboardItem::new_string("pasted".to_owned()));
    right_click(cx, input_pos);
    cx.simulate_keystrokes("down down enter");
    assert_eq!(input.read_with(cx, |i, _| i.text().to_string()), "pasted");

    // Undo reverts the paste, and Redo, the second enabled item after an undo, applies it again.
    right_click(cx, input_pos);
    cx.simulate_keystrokes("down enter");
    assert_eq!(input.read_with(cx, |i, _| i.text().to_string()), "");
    right_click(cx, input_pos);
    cx.simulate_keystrokes("down down enter");
    assert_eq!(input.read_with(cx, |i, _| i.text().to_string()), "pasted");

    // Read-only input: Select All works, Cut and Paste remain disabled.
    let ro = view.read_with(cx, |v, _| v.read_only.clone());
    let ro_pos = point(px(40.), px(128.));
    right_click(cx, ro_pos);
    cx.simulate_keystrokes("end enter");
    assert_eq!(ro.read_with(cx, |i, _| i.selection()), 0..6);
    // First enabled item in read-only menu with selection is Copy (Cut is disabled).
    right_click(cx, ro_pos);
    cx.simulate_keystrokes("down enter");
    assert_eq!(
        cx.read_from_clipboard().and_then(|item| item.text()),
        Some("locked".to_owned())
    );
    assert_eq!(ro.read_with(cx, |i, _| i.text().to_string()), "locked");

    // Disabled input does not open a context menu on right-click (caret stays empty at end).
    let disabled = view.read_with(cx, |v, _| v.disabled.clone());
    right_click(cx, point(px(40.), px(166.)));
    cx.simulate_keystrokes("end enter");
    assert!(disabled.read_with(cx, |i, _| i.selection().is_empty()));
}

#[gpui::test]
fn shift_tab_closes_button_menu_and_moves_focus(cx: &mut TestAppContext) {
    let (view, cx) = mount_menu_harness(cx);
    let read_only = view.read_with(cx, |v, _| v.read_only.clone());
    let read_only_focus = read_only.read_with(cx, Focusable::focus_handle);

    // Shift-Tab from the button wraps to the last tab stop, the read-only field.
    cx.simulate_click(point(px(40.), px(15.)), Modifiers::default());
    cx.simulate_keystrokes("shift-tab");
    assert!(cx.update(|window, _| read_only_focus.is_focused(window)));

    // A click where "First" was does nothing because the menu is closed.
    cx.simulate_click(point(px(60.), px(46.)), Modifiers::default());
    assert!(view.read_with(cx, |v, _| v.actions.is_empty()));
}

#[gpui::test]
fn tab_closes_text_input_context_menu_and_moves_focus(cx: &mut TestAppContext) {
    let (view, cx) = mount_menu_harness(cx);
    let input = view.read_with(cx, |v, _| v.input.clone());
    let read_only = view.read_with(cx, |v, _| v.read_only.clone());
    let read_only_focus = read_only.read_with(cx, Focusable::focus_handle);
    let selection = input.read_with(cx, |i, _| i.selection());

    right_click(cx, point(px(40.), px(90.)));
    cx.simulate_keystrokes("tab");
    assert!(cx.update(|window, _| read_only_focus.is_focused(window)));

    // A click where "Select All" was does nothing because the menu is closed.
    cx.simulate_click(point(px(60.), px(187.)), Modifiers::default());
    assert_eq!(input.read_with(cx, |i, _| i.selection()), selection);
}

#[gpui::test]
fn focus_moving_out_closes_context_menu(cx: &mut TestAppContext) {
    let (view, cx) = mount_menu_harness(cx);
    let input = view.read_with(cx, |v, _| v.input.clone());
    let input_focus = input.read_with(cx, Focusable::focus_handle);

    right_click(cx, point(px(40.), px(50.)));
    cx.update(|window, cx| window.focus(&input_focus, cx));
    cx.run_until_parked();
    assert!(cx.update(|window, _| input_focus.is_focused(window)));

    // A click where "First" was does nothing because the menu is closed.
    cx.simulate_click(point(px(60.), px(66.)), Modifiers::default());
    assert!(view.read_with(cx, |v, _| v.actions.is_empty()));
}
