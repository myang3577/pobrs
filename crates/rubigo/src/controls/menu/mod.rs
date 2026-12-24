mod keys;
mod popup;

use std::{cell::Cell, rc::Rc};

use gpui::{
    Anchor, AnyElement, App, Bounds, Context, CursorStyle, Div, ElementId, Entity, FocusHandle,
    Focusable, IntoElement, KeyDownEvent, MouseButton, Pixels, Point, Role, SharedString, Stateful,
    StyleRefinement, Subscription, Window, anchored, deferred, div, prelude::*, px,
};

use super::{button_padding, button_shape, focus_ring, track_bounds};
use crate::{Icon, IconName, TextTooltip, Theme, layers};
use popup::{MenuPopup, MenuPopupEvent};

pub use keys::OpenContextMenu;
pub(super) use keys::bind_keys;
pub use popup::{MenuAction, MenuItem};

type ItemBuilder = Box<dyn Fn(&mut Window, &mut App) -> Vec<MenuItem>>;
type KeyboardMenuBuilder =
    Box<dyn Fn(&mut Window, &mut App) -> (Option<Bounds<Pixels>>, Vec<MenuItem>)>;

struct OpenMenu {
    popup: Entity<MenuPopup>,
    _subscriptions: [Subscription; 2],
}

impl OpenMenu {
    /// Focus `popup` and call `on_dismiss` when it is dismissed or when the focus moves out of it.
    fn open<T: 'static>(
        popup: Entity<MenuPopup>,
        on_dismiss: impl Fn(&mut T, &mut Context<T>) + Copy + 'static,
        window: &mut Window,
        cx: &mut Context<T>,
    ) -> Self {
        let focus = popup.read(cx).focus_handle(cx);
        let subscriptions = [
            cx.subscribe(&popup, move |this, _, MenuPopupEvent::Dismiss, cx| {
                on_dismiss(this, cx);
                cx.notify();
            }),
            cx.on_focus_out(&focus, window, move |this, _, _, cx| {
                on_dismiss(this, cx);
                cx.notify();
            }),
        ];
        window.focus(&focus, cx);
        cx.notify();
        Self {
            popup,
            _subscriptions: subscriptions,
        }
    }
}

#[derive(Default)]
struct ContextMenuState {
    open: Option<(Point<Pixels>, OpenMenu)>,
    bounds: Rc<Cell<Bounds<Pixels>>>,
}

impl ContextMenuState {
    /// Open the menu at `position`. A menu opened from the keyboard highlights its first item.
    fn open_at(
        &mut self,
        position: Point<Pixels>,
        items: Vec<MenuItem>,
        from_keyboard: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let previous_focus = window.focused(cx);
        let popup = cx.new(|cx| MenuPopup::new(items, previous_focus, from_keyboard, None, cx));
        let entry = OpenMenu::open(popup, |this: &mut Self, _| this.open = None, window, cx);
        self.open = Some((position, entry));
    }
}

/// Wraps an element so right-clicking opens a themed menu at the pointer position.
///
/// [`OpenContextMenu`] (`Shift+F10` or the Menu key) opens the menu below the top-left corner of
/// the element while the focus is in it. The menu items are built on demand. Keyboard
/// navigation, Escape dismissal, click-outside dismissal, and focus restoration are built in.
#[derive(IntoElement)]
#[must_use]
pub struct ContextMenu {
    id: ElementId,
    child: AnyElement,
    build_items: ItemBuilder,
    keyboard_menu: Option<KeyboardMenuBuilder>,
    disabled: bool,
    style: StyleRefinement,
}

impl ContextMenu {
    /// Wrap `child` with a right-click menu built by `build_items`.
    pub fn new(
        id: impl Into<ElementId>,
        child: impl IntoElement,
        build_items: impl Fn(&mut Window, &mut App) -> Vec<MenuItem> + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            child: child.into_any_element(),
            build_items: Box::new(build_items),
            keyboard_menu: None,
            disabled: false,
            style: StyleRefinement::default(),
        }
    }

    /// Build a separate menu and anchor bounds for [`OpenContextMenu`] (`Shift+F10` or the Menu
    /// key), for example a focused listbox whose menu acts on the selected row at that row's
    /// bounds.
    ///
    /// When the returned bounds are non-empty and intersect the wrapper's bounds, the menu opens
    /// at those bounds; otherwise it falls back to the wrapper's own bounds.
    pub fn on_keyboard(
        mut self,
        build: impl Fn(&mut Window, &mut App) -> (Option<Bounds<Pixels>>, Vec<MenuItem>) + 'static,
    ) -> Self {
        self.keyboard_menu = Some(Box::new(build));
        self
    }

    /// Prevent the context menu from opening while `disabled` is true.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl Styled for ContextMenu {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ContextMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(
            ElementId::Name(format!("{}-ctx-menu-state", self.id).into()),
            cx,
            |_, _| ContextMenuState::default(),
        );
        let (open, bounds) = {
            let state = state.read(cx);
            let open = state
                .open
                .as_ref()
                .map(|(position, entry)| (*position, entry.popup.clone()));
            (open, state.bounds.clone())
        };
        let build_items = Rc::new(self.build_items);
        let key_build_items = build_items.clone();
        let keyboard_menu = self.keyboard_menu;
        let key_state = state.clone();
        let row_height = Theme::get(cx).space.row_height;
        let disabled = self.disabled;

        let mut wrapper = div()
            .id(self.id)
            .relative()
            .when(!disabled, |el| {
                el.on_mouse_down(MouseButton::Right, move |event, window, cx| {
                    let items = build_items(window, cx);
                    if items.is_empty() {
                        return;
                    }
                    cx.stop_propagation();
                    state.update(cx, |state, cx| {
                        state.open_at(event.position, items, false, window, cx);
                    });
                })
                .on_action(move |_: &OpenContextMenu, window, cx| {
                    let (anchor, items) = match &keyboard_menu {
                        Some(build) => build(window, cx),
                        None => (None, key_build_items(window, cx)),
                    };
                    if items.is_empty() {
                        cx.propagate();
                        return;
                    }
                    key_state.update(cx, |state, cx| {
                        let container = state.bounds.get();
                        let bounds = anchor
                            .filter(|b| {
                                b.size.width > px(0.)
                                    && b.size.height > px(0.)
                                    && (container.size.width <= px(0.)
                                        || container.size.height <= px(0.)
                                        || b.intersects(&container))
                            })
                            .unwrap_or(container);
                        let top = (bounds.top() + row_height).min(bounds.bottom());
                        let position = Point::new(bounds.left(), top);
                        state.open_at(position, items, true, window, cx);
                    });
                })
            })
            .child(track_bounds(bounds))
            .child(self.child)
            .when_some(open, |el, (position, popup)| {
                el.child(
                    deferred(
                        anchored()
                            .position(position)
                            .anchor(Anchor::TopLeft)
                            .snap_to_window_with_margin(px(4.))
                            .child(popup),
                    )
                    .with_priority(layers::MENU),
                )
            });

        wrapper.style().refine(&self.style);
        wrapper
    }
}

struct ButtonMenuState {
    focus_handle: FocusHandle,
    trigger_bounds: Rc<Cell<Bounds<Pixels>>>,
    open: Option<OpenMenu>,
}

impl ButtonMenuState {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle().tab_stop(true),
            trigger_bounds: Rc::new(Cell::new(Bounds::default())),
            open: None,
        }
    }

    fn open(
        &mut self,
        items: Vec<MenuItem>,
        highlight_first: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if items.is_empty() {
            return;
        }
        let trigger_focus = self.focus_handle.clone();
        let trigger_bounds = self.trigger_bounds.clone();
        let popup = cx.new(|cx| {
            MenuPopup::new(
                items,
                Some(trigger_focus),
                highlight_first,
                Some(trigger_bounds),
                cx,
            )
        });
        self.open = Some(OpenMenu::open(
            popup,
            |this: &mut Self, _| this.open = None,
            window,
            cx,
        ));
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(entry) = self.open.take() {
            entry
                .popup
                .update(cx, |popup, cx| popup.restore_focus(window, cx));
            cx.notify();
        }
    }
}

/// A button that opens an anchored menu when clicked or activated from the keyboard.
#[derive(IntoElement)]
#[must_use]
pub struct Menu {
    id: ElementId,
    label: SharedString,
    build_items: ItemBuilder,
    icon: Option<IconName>,
    icon_only: bool,
    disabled: bool,
    compact: bool,
    style: StyleRefinement,
}

impl Menu {
    /// Create a button menu whose items are built when the user opens it.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        build_items: impl Fn(&mut Window, &mut App) -> Vec<MenuItem> + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            build_items: Box::new(build_items),
            icon: None,
            icon_only: false,
            disabled: false,
            compact: false,
            style: StyleRefinement::default(),
        }
    }

    /// Set whether the menu button accepts input.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Draw only `icon`. The label names the button for assistive technology and is its tooltip.
    pub fn icon_only(mut self, icon: IconName) -> Self {
        self.icon_only = true;
        self.icon(icon)
    }

    /// Draw `icon` before the label.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Reduce vertical padding for toolbars.
    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }

    fn bind_trigger(
        button: Stateful<Div>,
        state: Entity<ButtonMenuState>,
        focus: &FocusHandle,
        is_open: bool,
        build_items: ItemBuilder,
        theme: &Theme,
    ) -> Stateful<Div> {
        let colors = theme.controls.button;
        let build_items = Rc::new(build_items);
        let mouse_state = state.clone();
        let mouse_build = build_items.clone();
        button
            .track_focus(focus)
            .bg(if is_open {
                colors.bg.active
            } else {
                colors.bg.normal
            })
            .text_color(if is_open {
                colors.text.active
            } else {
                colors.text.normal
            })
            .cursor_pointer()
            .hover(|style| style.bg(colors.bg.hover).text_color(colors.text.hover))
            .active(|style| style.bg(colors.bg.active).text_color(colors.text.active))
            .focus_visible(|style| focus_ring(style, theme))
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                cx.stop_propagation();
                if mouse_state.read(cx).open.is_some() {
                    mouse_state.update(cx, |s, cx| s.close(window, cx));
                } else {
                    let items = mouse_build(window, cx);
                    mouse_state.update(cx, |s, cx| s.open(items, false, window, cx));
                }
            })
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                let key = event.keystroke.key.as_str();
                if matches!(key, "enter" | "space" | "down")
                    && !event.keystroke.modifiers.modified()
                {
                    cx.stop_propagation();
                    let items = build_items(window, cx);
                    state.update(cx, |s, cx| s.open(items, true, window, cx));
                }
            })
    }
}

impl Styled for Menu {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Menu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(
            ElementId::Name(format!("{}-menu-state", self.id).into()),
            cx,
            |_, cx| ButtonMenuState::new(cx),
        );
        let (focus_handle, trigger_bounds, popup) = {
            let guard = state.read(cx);
            (
                guard.focus_handle.clone(),
                guard.trigger_bounds.clone(),
                guard.open.as_ref().map(|entry| entry.popup.clone()),
            )
        };
        let theme = Theme::get(cx);
        let colors = theme.controls.button;

        let button = div()
            .id(self.id)
            .relative()
            .role(Role::Button)
            .aria_label(self.label.clone())
            .flex()
            .items_center()
            .justify_between()
            .child(track_bounds(trigger_bounds.clone()));
        let mut button = button_shape(button, self.compact, theme);
        let icon = self.icon.map(|icon| {
            let size = if self.icon_only {
                theme.text.size * theme.text.line_height
            } else {
                theme.text.size
            };
            Icon::new(icon).size(size).color(colors.text.normal)
        });
        button = if self.icon_only {
            let label = self.label;
            button
                // The button is square.
                .px(button_padding(self.compact, theme).1)
                .children(icon)
                .tooltip(move |_, cx| cx.new(|_| TextTooltip(label.clone())).into())
        } else {
            button.children(icon).child(self.label).child(
                Icon::new(IconName::ChevronDown)
                    .size(theme.text.size)
                    .color(theme.colors.text_muted),
            )
        };
        button = if self.disabled {
            button
                .text_color(colors.text.disabled)
                .bg(colors.bg.disabled)
                .opacity(theme.controls.disabled_opacity)
                .cursor(CursorStyle::OperationNotAllowed)
        } else {
            Self::bind_trigger(
                button,
                state,
                &focus_handle,
                popup.is_some(),
                self.build_items,
                theme,
            )
        };

        if let Some(popup) = popup {
            button = button.child(
                deferred(
                    anchored()
                        .attach(trigger_bounds.get(), Anchor::BottomLeft)
                        .anchor(Anchor::TopLeft)
                        .snap_to_window_with_margin(px(4.))
                        .child(popup),
                )
                .with_priority(layers::MENU),
            );
        }

        button.style().refine(&self.style);
        button
    }
}
