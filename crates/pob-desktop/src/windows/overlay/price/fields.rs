//! The fields and the slider of the value of a filter.

use gpui::{App, AppContext, Context, Entity, Subscription, Window, px};
use pob_session::import::trade::price_check::{PriceBound, PriceFilter};
use rubigo::{NumberField, NumberFieldEvent, Slider, SliderEvent, TextInputEvent};

use super::PricePopup;

/// The width of the slider of a stat.
const SLIDER_WIDTH: f32 = 210.;

/// The controls for the values of a filter.
pub(super) struct FilterFields {
    pub(super) min: Option<Entity<NumberField>>,
    pub(super) max: Option<Entity<NumberField>>,
    /// Changes the minimum, or the maximum when a lower value is better.
    pub(super) slider: Option<Entity<Slider>>,
    _subscriptions: Vec<Subscription>,
}

impl FilterFields {
    /// The controls of `filter`, which is the filter `index`.
    pub(super) fn new(
        index: usize,
        filter: &PriceFilter,
        window: &mut Window,
        cx: &mut Context<PricePopup>,
    ) -> Self {
        let (has_min, has_max) = match filter.bound {
            PriceBound::Fixed => (false, false),
            PriceBound::Min if filter.is_fact => (true, false),
            PriceBound::Min | PriceBound::Max | PriceBound::Both => (true, true),
        };
        let mut subscriptions = Vec::new();
        let mut field = |is_min: bool, cx: &mut Context<PricePopup>| {
            let (field, changes) = PricePopup::field(index, filter, is_min, window, cx);
            subscriptions.extend(changes);
            field
        };
        let min = has_min.then(|| field(true, cx));
        let max = has_max.then(|| field(false, cx));
        let slider = PricePopup::slider(index, filter, cx).map(|(slider, moved)| {
            subscriptions.push(moved);
            slider
        });
        Self {
            min,
            max,
            slider,
            _subscriptions: subscriptions,
        }
    }
}

impl PricePopup {
    /// The slider of `filter`, which is the filter `index`.
    fn slider(
        index: usize,
        filter: &PriceFilter,
        cx: &mut Context<Self>,
    ) -> Option<(Entity<Slider>, Subscription)> {
        let range = filter.slider?;
        let is_min = filter.slides_minimum();
        let (name, value) = if is_min {
            ("Minimum", filter.min)
        } else {
            ("Maximum", filter.max)
        };
        let label = format!("{name} {}", filter.text);
        let slider = cx.new(|cx| {
            let value = value.unwrap_or(range.min);
            let id = ("price-slider", index);
            Slider::new(id, range.min, range.max, range.step, value, cx)
                .width(px(SLIDER_WIDTH))
                .aria_label(label)
        });
        let moved = cx.subscribe(&slider, move |popup, _, event, cx| {
            let SliderEvent::Change(value) = *event else {
                return;
            };
            let fields = &popup.fields[index];
            let field = if is_min { &fields.min } else { &fields.max };
            if let Some(field) = field {
                field.update(cx, |field, cx| field.set_value(Some(value), cx));
            }
            popup.store_value(index, is_min, Some(value), cx);
        });
        Some((slider, moved))
    }

    /// The field for the minimum or the maximum of `filter`, which is the filter `index`.
    fn field(
        index: usize,
        filter: &PriceFilter,
        is_min: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Entity<NumberField>, [Subscription; 2]) {
        let (label, placeholder, value) = if is_min {
            ("Minimum", "min", filter.min)
        } else {
            ("Maximum", "max", filter.max)
        };
        let label = format!("{label} {}", filter.text);
        let field = cx.new(|cx| {
            NumberField::new(value, window, cx)
                .clearable()
                .compact(cx)
                .aria_label(label, cx)
        });
        let other = if is_min { filter.max } else { filter.min };
        field.update(cx, |field, _| field.set_first_step(other));
        let input = field.read(cx).input().clone();
        input.update(cx, |input, cx| input.set_placeholder(placeholder, cx));
        let typed = cx.subscribe(&input, move |popup, input, event, cx| {
            if matches!(event, TextInputEvent::Change) {
                let mut filter = popup.item.shown.check.filters[index].clone();
                let value = if is_min {
                    &mut filter.min
                } else {
                    &mut filter.max
                };
                *value = None;
                let has_text = !input.read(cx).text().trim().is_empty();
                popup.set_filter(index, has_text || filter.has_effect(), cx);
            }
        });
        // The arrow keys change the value without a change of the text by the user.
        let committed = cx.subscribe(&field, move |popup, _, event, cx| {
            let NumberFieldEvent::Commit(value) = *event;
            popup.store_value(index, is_min, value, cx);
        });
        (field, [typed, committed])
    }

    /// Stores the new minimum or maximum of the filter `index`.
    fn store_value(
        &mut self,
        index: usize,
        is_min: bool,
        value: Option<f64>,
        cx: &mut Context<Self>,
    ) {
        let filter = &mut self.item.shown.check.filters[index];
        let fields = &self.fields[index];
        if let (Some(slider), Some(value)) = (&fields.slider, value)
            && is_min == filter.slides_minimum()
        {
            slider.update(cx, |slider, cx| slider.set_value(value, cx));
        }
        let (stored, other) = if is_min {
            (&mut filter.min, &fields.max)
        } else {
            (&mut filter.max, &fields.min)
        };
        // [`Self::read_fields`] can store a value before its event comes.
        if *stored == value {
            return;
        }
        *stored = value;
        if let Some(other) = other {
            other.update(cx, |other, _| other.set_first_step(value));
        }
        let on = filter.has_effect();
        self.set_filter(index, on, cx);
    }

    /// Reads the fields, also one that the user still edits. `false` when a filter that is on
    /// has a field without a number. That field shows it.
    pub(super) fn read_fields(&mut self, cx: &mut Context<Self>) -> bool {
        let mut valid = true;
        let mut read = |field: &Option<Entity<NumberField>>,
                        on: bool,
                        value: &mut Option<f64>,
                        cx: &mut App| {
            if let Some(field) = field {
                *value = field.update(cx, |field, cx| {
                    field.commit(cx);
                    valid &= !on || !field.input().read(cx).is_invalid();
                    field.value()
                });
            }
        };
        for (fields, filter) in self.fields.iter().zip(&mut self.item.shown.check.filters) {
            read(&fields.min, filter.on, &mut filter.min, cx);
            read(&fields.max, filter.on, &mut filter.max, cx);
            for (field, other) in [(&fields.min, filter.max), (&fields.max, filter.min)] {
                if let Some(field) = field {
                    field.update(cx, |field, _| field.set_first_step(other));
                }
            }
        }
        if valid {
            for filter in &mut self.item.shown.check.filters {
                filter.on &= filter.has_effect();
            }
        }
        valid
    }
}
