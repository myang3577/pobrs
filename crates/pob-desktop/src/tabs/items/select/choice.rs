//! A drop-down whose options stand for typed values.

use gpui::{App, AppContext, Context, Div, Entity, SharedString, Subscription};
use rubigo::{Select, SelectEntry, SelectEvent};

use super::super::hover::tagged;

/// A [`Select`] and the value of each of its options.
pub(crate) struct Choice<T> {
    select: Entity<Select>,
    values: Vec<T>,
    entries: Vec<SelectEntry>,
}

/// Creates a standard [`Select`] entity for a [`Choice`].
pub(crate) fn select(
    id: impl Into<SharedString>,
    aria_label: impl Into<SharedString>,
    cx: &mut App,
) -> Entity<Select> {
    select_with(id, aria_label, |select, _| select, cx)
}

/// Creates a [`Select`] entity for a [`Choice`] with the options of `configure`.
pub(crate) fn select_with(
    id: impl Into<SharedString>,
    aria_label: impl Into<SharedString>,
    configure: impl FnOnce(Select, &mut Context<Select>) -> Select,
    cx: &mut App,
) -> Entity<Select> {
    let id = id.into();
    let aria_label = aria_label.into();
    cx.new(|cx| {
        let select = Select::new(id, Vec::new(), cx).aria_label(aria_label);
        configure(select, cx)
    })
}

impl<T: Clone + PartialEq + 'static> Choice<T> {
    /// Binds `select` so `on_change` gets the chosen value.
    pub(crate) fn new<V: 'static>(
        select: Entity<Select>,
        access: impl Fn(&V) -> Option<&Self> + 'static,
        on_change: impl Fn(&mut V, T, &mut Context<V>) + 'static,
        cx: &mut Context<V>,
    ) -> (Self, Subscription) {
        let subscription = cx.subscribe(&select, move |view, _, event: &SelectEvent, cx| {
            let SelectEvent::Change(index) = *event else {
                return;
            };
            let Some(value) = access(view).and_then(|choice| choice.values.get(index).cloned())
            else {
                return;
            };
            on_change(view, value, cx);
        });
        (
            Self {
                select,
                values: Vec::new(),
                entries: Vec::new(),
            },
            subscription,
        )
    }

    /// The drop-down.
    pub(crate) const fn select(&self) -> &Entity<Select> {
        &self.select
    }

    /// The drop-down with a debug selector of its ID.
    pub(crate) fn tagged(&self, cx: &App) -> Div {
        tagged(self.select.read(cx).id().to_string(), self.select.clone())
    }

    /// Shows `options` with `selected` chosen. A drop-down without options or with `disabled` is
    /// disabled.
    pub(crate) fn set(
        &mut self,
        options: Vec<(String, T)>,
        selected: Option<&T>,
        disabled: bool,
        cx: &mut App,
    ) {
        self.set_entries(
            options
                .into_iter()
                .map(|(label, value)| (SelectEntry::option(label), value))
                .collect(),
            selected,
            disabled,
            cx,
        );
    }

    /// Shows options that carry their own presentation.
    pub(crate) fn set_entries(
        &mut self,
        options: Vec<(SelectEntry, T)>,
        selected: Option<&T>,
        disabled: bool,
        cx: &mut App,
    ) {
        let (entries, values): (Vec<_>, Vec<_>) = options.into_iter().unzip();
        let index = selected.and_then(|value| values.iter().position(|entry| entry == value));
        let entries_changed = entries != self.entries;
        self.values = values;
        if entries_changed {
            self.entries.clone_from(&entries);
        }
        self.select.update(cx, |select, cx| {
            if entries_changed {
                select.set_entries(entries, cx);
            }
            if select.selected_index() != index {
                select.set_selected(index, cx);
            }
            select.set_disabled(disabled, cx);
        });
    }
}
