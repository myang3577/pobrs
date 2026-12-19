//! Node choice pickers and tree click handlers: class/ascendancy clicks, `PoE` 2 attribute and
//! variant pickers, `PoE` 1 tattoo/runegraft picker, and `PoE` 2 node note editor.

pub(crate) mod attribute;
pub(crate) mod class_click;
pub(crate) mod note;
pub(crate) mod tattoo;
pub(crate) mod variant;

use gpui::{AnyElement, App, Context, Entity, SharedString, Window};
use pob_session::BuildView;
use rubigo::{Button, Modal, Select, SelectEntry, SelectOption};

use self::attribute::{AttributePickerState, HeldAttributeKeys};
use self::note::NodeNoteState;
use self::tattoo::TattooPickerState;
use self::variant::VariantPickerState;
use crate::session::SessionController;

/// Allocates `path` when it spans multiple nodes, otherwise toggles `node_id`.
pub(crate) fn allocate_path_or_node(
    session: &mut SessionController,
    node_id: u32,
    path: Vec<u32>,
    mode: u32,
    cx: &mut Context<SessionController>,
) {
    if path.len() >= 2 {
        session.run_edit(
            move |session| session.allocate_passive_nodes(&path, mode),
            cx,
        );
    } else {
        session.run_edit(
            move |session| session.toggle_passive_node(node_id, mode),
            cx,
        );
    }
}

/// Clears `target` when its build generation no longer matches `generation`.
pub(crate) fn clear_if_stale<T>(target: &mut Option<T>, generation: u64, gen_of: fn(&T) -> u64) {
    if target.as_ref().is_some_and(|t| gen_of(t) != generation) {
        *target = None;
    }
}

/// Modal target tagged with the build generation it was opened for.
pub(crate) trait GenerationScoped {
    fn generation(&self) -> u64;
}

/// Optional target slot that closes itself whenever the active build generation advances.
#[derive(Debug, Clone)]
pub(crate) struct TargetSlot<T>(Option<T>);

impl<T> Default for TargetSlot<T> {
    fn default() -> Self {
        Self(None)
    }
}

impl<T: GenerationScoped> TargetSlot<T> {
    #[must_use]
    pub(crate) const fn is_open(&self) -> bool {
        self.0.is_some()
    }

    #[must_use]
    pub(crate) const fn get(&self) -> Option<&T> {
        self.0.as_ref()
    }

    pub(crate) fn open(&mut self, target: T) {
        self.0 = Some(target);
    }

    pub(crate) fn close(&mut self) -> bool {
        self.0.take().is_some()
    }

    pub(crate) fn sync_generation(&mut self, generation: u64) {
        clear_if_stale(&mut self.0, generation, T::generation);
    }
}

/// Shared session and entity handles for rendering a tree modal or popover.
pub(crate) struct ModalContext<'a, 'b, V: 'static, S> {
    pub(crate) session: &'a Entity<SessionController>,
    pub(crate) access: fn(&mut V) -> &mut S,
    pub(crate) cx: &'a Context<'b, V>,
}

impl<V: 'static, S> Clone for ModalContext<'_, '_, V, S> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<V: 'static, S> Copy for ModalContext<'_, '_, V, S> {}

/// Populates a [`Select`] with labeled options whose hover tooltips join non-empty stat lines.
pub(crate) fn populate_tooltip_select(
    select: &Entity<Select>,
    items: impl IntoIterator<Item = (String, Vec<String>)>,
    selected_ix: Option<usize>,
    cx: &mut App,
) {
    let entries = items
        .into_iter()
        .map(|(label, stats)| {
            let mut opt = SelectOption::new(label);
            if !stats.is_empty() {
                opt = opt.tooltip(stats.join("\n"));
            }
            SelectEntry::Option(opt)
        })
        .collect();
    select.update(cx, |select, cx| {
        select.set_entries(entries, cx);
        select.set_selected(selected_ix, cx);
    });
}

/// Builds a modal whose close callback invokes `close_fn(access(view))` and notifies `V`.
pub(crate) fn closeable_modal<V: 'static, S: 'static>(
    id: &'static str,
    title: impl Into<SharedString>,
    close_button: bool,
    access: fn(&mut V) -> &mut S,
    close_fn: fn(&mut S) -> bool,
    cx: &Context<V>,
) -> Modal {
    let entity = cx.entity().downgrade();
    Modal::new(id, title)
        .close_button(close_button)
        .on_close(move |_, cx| {
            let _ = entity.update(cx, |view, cx| {
                close_fn(access(view));
                cx.notify();
            });
        })
}

/// Builds a standard Cancel button that invokes `close_fn(access(view))` and notifies `V`.
pub(crate) fn cancel_modal_button<V: 'static, S: 'static>(
    id: &'static str,
    access: fn(&mut V) -> &mut S,
    close_fn: fn(&mut S) -> bool,
    cx: &Context<V>,
) -> Button {
    let entity = cx.entity().downgrade();
    Button::new(id, "Cancel").on_click(move |_, _, cx| {
        let _ = entity.update(cx, |view, cx| {
            close_fn(access(view));
            cx.notify();
        });
    })
}

/// Accessors for rendering each node choice modal inside `V`.
pub(crate) struct ChoiceModalAccess<V: 'static> {
    pub(crate) attribute: fn(&mut V) -> &mut AttributePickerState,
    pub(crate) variant: fn(&mut V) -> &mut VariantPickerState,
    pub(crate) tattoo: fn(&mut V) -> &mut TattooPickerState,
    pub(crate) note: fn(&mut V) -> &mut NodeNoteState,
}

/// Combined state for all node choice modals and held attribute hotkeys.
pub(crate) struct ChoicesState {
    pub(crate) attribute: AttributePickerState,
    pub(crate) held_attributes: HeldAttributeKeys,
    pub(crate) variant: VariantPickerState,
    pub(crate) tattoo: TattooPickerState,
    pub(crate) note: NodeNoteState,
}

impl ChoicesState {
    /// Creates all node choice picker states.
    pub(crate) fn new<V: 'static>(
        access_attr: fn(&mut V) -> &mut AttributePickerState,
        access_var: fn(&mut V) -> &mut VariantPickerState,
        access_tat: fn(&mut V) -> &mut TattooPickerState,
        window: &mut Window,
        cx: &mut Context<V>,
    ) -> Self {
        Self {
            attribute: AttributePickerState::new(access_attr, cx),
            held_attributes: HeldAttributeKeys::default(),
            variant: VariantPickerState::new(access_var, cx),
            tattoo: TattooPickerState::new(access_tat, cx),
            note: NodeNoteState::new(window, cx),
        }
    }

    /// Whether any node choice modal is currently open.
    #[must_use]
    pub(crate) const fn has_open_modal(&self) -> bool {
        self.attribute.target.is_open()
            || self.variant.target.is_open()
            || self.tattoo.target.is_open()
            || self.note.target.is_open()
    }

    /// Closes every open node choice modal.
    pub(crate) fn close_all(&mut self) -> bool {
        let a = self.attribute.target.close();
        let v = self.variant.target.close();
        let t = self.tattoo.target.close();
        let n = self.note.target.close();
        a || v || t || n
    }

    /// Dismisses stale modals when the build generation changes.
    pub(crate) fn sync_generation(&mut self, generation: u64) {
        self.attribute.target.sync_generation(generation);
        self.variant.target.sync_generation(generation);
        self.tattoo.target.sync_generation(generation);
        self.note.target.sync_generation(generation);
    }

    /// Renders whichever choice picker modal is currently open.
    pub(crate) fn render<V: 'static>(
        &self,
        build: Option<&BuildView>,
        session: &Entity<SessionController>,
        access: &ChoiceModalAccess<V>,
        cx: &Context<V>,
    ) -> Option<AnyElement> {
        if let Some(el) = self.attribute.render(ModalContext {
            session,
            access: access.attribute,
            cx,
        }) {
            return Some(el);
        }
        if let Some(el) = self.variant.render(ModalContext {
            session,
            access: access.variant,
            cx,
        }) {
            return Some(el);
        }
        if let Some(build) = build
            && let Some(el) = self.tattoo.render(
                build,
                ModalContext {
                    session,
                    access: access.tattoo,
                    cx,
                },
            )
        {
            return Some(el);
        }
        self.note.render(ModalContext {
            session,
            access: access.note,
            cx,
        })
    }
}
