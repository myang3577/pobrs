//! The stateful controls of the options: number fields and drop-down lists. A check box has no
//! state of its own.

use gpui::{AppContext, Context, Entity, SharedString, Subscription, Window};
use pob_data_gen::game_data::{ConfigOptionKind, ConfigOptionValue};
use pob_workbench::views::config_tab::{config_edit, value_text};
use rubigo::{NumberField, NumberFieldEvent, Select, SelectEntry, SelectEvent};

use super::ConfigTab;
use super::row::{OptionModel, find_option};

/// The control of a number or list option.
pub(super) enum OptionControl {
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

impl OptionControl {
    /// The control entity, for drawing.
    pub(super) fn element(&self) -> gpui::AnyView {
        match self {
            Self::Number { field, .. } => field.clone().into(),
            Self::List { select, .. } => select.clone().into(),
        }
    }
}

/// The number that a field shows for `shown`. A blank field shows the placeholder.
fn number_of(shown: &str) -> Option<f64> {
    shown.parse().ok()
}

fn new_number_field(
    option: &OptionModel,
    window: &mut Window,
    cx: &mut Context<ConfigTab>,
) -> Entity<NumberField> {
    let kind = option.option.kind;
    let label = option.option.label.clone();
    cx.new(|cx| {
        let mut field = NumberField::new(number_of(&option.shown), window, cx)
            .clearable()
            .aria_label(label, cx);
        if kind != ConfigOptionKind::Float {
            field = field.integer();
        }
        if matches!(kind, ConfigOptionKind::Count | ConfigOptionKind::Float) {
            field = field.range(0., f64::INFINITY);
        }
        field
    })
}

fn list_labels(option: &OptionModel) -> Vec<SharedString> {
    option
        .choices
        .iter()
        .map(|choice| SharedString::from(choice.label.clone()))
        .collect()
}

impl ConfigTab {
    /// Creates the control of `option` or brings its value, entries, and state up to date.
    pub(super) fn sync_control(
        &mut self,
        option: &OptionModel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let id = option.option.id.clone();
        if !self.controls.contains_key(&id) {
            let control = Self::new_control(option, window, cx);
            self.controls.insert(id.clone(), control);
        }
        match self.controls.get_mut(&id) {
            Some(OptionControl::Number { field, .. }) => {
                let value = number_of(&option.shown);
                let placeholder = option.value.placeholder.clone();
                field.update(cx, |field, cx| {
                    if field.value() != value {
                        field.set_value(value, cx);
                    }
                    field
                        .input()
                        .update(cx, |input, cx| input.set_placeholder(placeholder, cx));
                });
            }
            Some(OptionControl::List { select, labels, .. }) => {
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
            None => {}
        }
    }

    fn new_control(
        option: &OptionModel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> OptionControl {
        let id = option.option.id.clone();
        if option.option.kind == ConfigOptionKind::List {
            let labels = list_labels(option);
            let entries = labels.iter().cloned().map(SelectEntry::option).collect();
            let label = option.option.label.clone();
            let select = cx.new(|cx| {
                Select::new(SharedString::from(format!("config-list-{id}")), entries, cx)
                    .aria_label(label)
            });
            let subscription = cx.subscribe(&select, move |tab, _, event, cx| match *event {
                SelectEvent::Change(index) => tab.choose(&id, index, cx),
                SelectEvent::Point(index) => tab.set_pointed(&id, index, cx),
            });
            return OptionControl::List {
                select,
                labels,
                _subscription: subscription,
            };
        }
        let field = new_number_field(option, window, cx);
        let subscription = cx.subscribe(&field, move |tab, _, event, cx| {
            let NumberFieldEvent::Commit(value) = *event;
            tab.apply(&id, value.map(ConfigOptionValue::Number).as_ref(), cx);
        });
        OptionControl::Number {
            field,
            _subscription: subscription,
        }
    }

    fn choose(&mut self, id: &str, index: usize, cx: &mut Context<Self>) {
        let value = find_option(&self.frame, id)
            .and_then(|option| option.choices.get(index))
            .map(|choice| choice.value.clone());
        if let Some(value) = value {
            self.apply(id, Some(&value), cx);
        }
    }

    /// Sets the option with `id` to `value`, or restores its default for `None`. A value equal to
    /// the shown one changes nothing.
    pub(super) fn apply(
        &mut self,
        id: &str,
        value: Option<&ConfigOptionValue>,
        cx: &mut Context<Self>,
    ) {
        let Some(option) = find_option(&self.frame, id) else {
            return;
        };
        if option.locked || value.is_some_and(|value| value_text(value) == option.shown) {
            return;
        }
        let Some(edit) = config_edit(&option.row(), value) else {
            return;
        };
        self.store.update(cx, |store, cx| {
            store.run_edit(move |workbench| workbench.apply_config_edit(edit), cx);
        });
    }
}
