//! The stateful controls of the options: number fields and drop-down lists. A check box has no
//! state of its own.

use gpui::{App, AppContext, Context, Entity, SharedString, Subscription, Window};
use pob_data_gen::game_data::{ConfigOptionKind, ConfigOptionValue};
use pob_session::views::config_tab::{ConfigEdit, config_edit, value_text};
use rubigo::{NumberField, NumberFieldEvent, Select, SelectEntry, SelectEvent};

use super::ConfigTab;
use super::row::OptionModel;

/// The control of a number or list option.
pub(crate) enum OptionControl {
    Number {
        field: Entity<NumberField>,
        _subscription: Subscription,
    },
    List {
        select: Entity<Select>,
        labels: Vec<SharedString>,
        _subscription: Subscription,
    },
}

/// What a control reports to the view that owns it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum OptionInput {
    /// The user chose the list entry at the index.
    Choose(usize),
    /// An open list points at the entry at the index, or the list closed.
    Point(Option<usize>),
    /// The user committed a number, or cleared the field.
    Commit(Option<f64>),
}

/// The number that a field shows for `shown`. A blank field shows the placeholder.
fn number_of(shown: &str) -> Option<f64> {
    shown.parse().ok()
}

fn list_labels(option: &OptionModel) -> Vec<SharedString> {
    option
        .choices
        .iter()
        .map(|choice| SharedString::from(choice.label.clone()))
        .collect()
}

impl OptionControl {
    /// The control of `option` with the element id `id` and the accessible name `label`. It
    /// reports its input to `on_input`. A compact number field fits in a tile.
    pub(crate) fn new<V: 'static>(
        option: &OptionModel,
        id: SharedString,
        label: SharedString,
        compact: bool,
        window: &mut Window,
        cx: &mut Context<V>,
        on_input: impl Fn(&mut V, OptionInput, &mut Context<V>) + 'static,
    ) -> Self {
        let kind = option.option.kind;
        if kind == ConfigOptionKind::List {
            let labels = list_labels(option);
            let entries = labels.iter().cloned().map(SelectEntry::option).collect();
            let select = cx.new(|cx| Select::new(id, entries, cx).aria_label(label));
            let subscription = cx.subscribe(&select, move |view, _, event, cx| match *event {
                SelectEvent::Change(index) => on_input(view, OptionInput::Choose(index), cx),
                SelectEvent::Point(index) => on_input(view, OptionInput::Point(index), cx),
            });
            return Self::List {
                select,
                labels,
                _subscription: subscription,
            };
        }
        let shown = number_of(&option.shown);
        let field = cx.new(|cx| {
            let mut field = NumberField::new(shown, window, cx)
                .clearable()
                .aria_label(label, cx);
            if compact {
                field = field.compact(cx);
            }
            if kind != ConfigOptionKind::Float {
                field = field.integer();
            }
            if matches!(kind, ConfigOptionKind::Count | ConfigOptionKind::Float) {
                field = field.range(0., f64::INFINITY);
            }
            field
        });
        let subscription = cx.subscribe(&field, move |view, _, event, cx| {
            let NumberFieldEvent::Commit(value) = *event;
            on_input(view, OptionInput::Commit(value), cx);
        });
        Self::Number {
            field,
            _subscription: subscription,
        }
    }

    /// The control entity, for drawing.
    pub(crate) fn element(&self) -> gpui::AnyView {
        match self {
            Self::Number { field, .. } => field.clone().into(),
            Self::List { select, .. } => select.clone().into(),
        }
    }

    /// Brings the value, the entries, and the state of the control up to date with `option`.
    pub(crate) fn sync(&mut self, option: &OptionModel, cx: &mut App) {
        match self {
            Self::Number { field, .. } => {
                let value = number_of(&option.shown);
                let placeholder = option.placeholder().to_owned();
                field.update(cx, |field, cx| {
                    if field.value() != value {
                        field.set_value(value, cx);
                    }
                    field
                        .input()
                        .update(cx, |input, cx| input.set_placeholder(placeholder, cx));
                });
            }
            Self::List { select, labels, .. } => {
                let next = list_labels(option);
                let entries = (*labels != next).then(|| {
                    next.iter()
                        .map(|label| SelectEntry::option(label.clone()))
                        .collect()
                });
                *labels = next;
                let selected = option.selected_choice();
                let locked = option.locked;
                select.update(cx, |select, cx| {
                    if let Some(entries) = entries {
                        select.set_entries(entries, cx);
                    }
                    if select.selected_index() != selected {
                        select.set_selected(selected, cx);
                    }
                    select.set_disabled(locked, cx);
                });
            }
        }
    }
}

impl ConfigTab {
    /// Creates the control of `option` or brings its value, entries, and state up to date. The
    /// control of a count is compact while it is in a tile.
    pub(super) fn sync_control(
        &mut self,
        option: &OptionModel,
        compact: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let id = option.option.id.clone();
        let current = self.controls.get(&id).map(|(current, _)| *current);
        if current != Some(compact) {
            let owned = id.clone();
            let control = OptionControl::new(
                option,
                SharedString::from(format!("config-list-{id}")),
                option.option.label.clone().into(),
                compact,
                window,
                cx,
                move |tab: &mut Self, input, cx| match input {
                    OptionInput::Choose(index) => tab.choose(&owned, index, cx),
                    OptionInput::Point(index) => tab.set_pointed(&owned, index, cx),
                    OptionInput::Commit(value) => {
                        tab.apply(&owned, value.map(ConfigOptionValue::Number).as_ref(), cx);
                    }
                },
            );
            self.controls.insert(id.clone(), (compact, control));
        }
        if let Some((_, control)) = self.controls.get_mut(&id) {
            control.sync(option, cx);
        }
    }

    fn choose(&self, id: &str, index: usize, cx: &mut Context<Self>) {
        let value = self
            .option(id)
            .and_then(|option| option.choices.get(index))
            .map(|choice| choice.value.clone());
        if let Some(value) = value {
            self.apply(id, Some(&value), cx);
        }
    }

    /// Sets the option with `id` to `value`, or restores its default for `None`. A value equal to
    /// the shown one changes nothing.
    pub(super) fn apply(
        &self,
        id: &str,
        value: Option<&ConfigOptionValue>,
        cx: &mut Context<Self>,
    ) {
        let Some(option) = self.option(id) else {
            return;
        };
        if option.locked || value.is_some_and(|value| value_text(value) == option.shown) {
            return;
        }
        self.run_edits(config_edit(&option.row(), value).into_iter().collect(), cx);
    }

    /// The option with `id`, also when the search hides it.
    pub(super) fn option(&self, id: &str) -> Option<&OptionModel> {
        self.page
            .find(id)
            .or_else(|| self.unfiltered.as_ref()?.find(id))
    }

    /// The options that a reset of the option with `id` changes: the option, and for a tile also
    /// its count.
    pub(super) fn resettable(&self, id: &str) -> Option<Vec<String>> {
        let (_, entry) = self.page.entry_of(id)?;
        Some(entry.resettable(id))
    }

    /// Restores the defaults of the options in one undo step.
    pub(super) fn reset(&self, ids: &[String], cx: &mut Context<Self>) {
        let edits = ids
            .iter()
            .filter_map(|id| self.option(id))
            .filter(|option| option.is_resettable())
            .filter_map(|option| config_edit(&option.row(), None))
            .collect();
        self.run_edits(edits, cx);
    }

    fn run_edits(&self, edits: Vec<ConfigEdit>, cx: &mut Context<Self>) {
        if edits.is_empty() {
            return;
        }
        self.session.update(cx, |session, cx| {
            session.run_edit(move |session| session.apply_config_edits(edits), cx);
        });
    }
}
