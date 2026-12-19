//! The variant drop-downs and the modifier range lines of the display item (upstream `ItemsTab`
//! `displayItemVariant*` and `rangeLineList`).

use pob_build::{FoulbornMod, ItemControlsMeta, ItemRollableMod, VariantOption, VariantSlot};

/// A variant drop-down of the display item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariantSelector {
    /// The selector that a choice sets.
    pub slot: VariantSlot,
    /// The accessible label of the drop-down.
    pub label: String,
    /// The chosen variant ID, if any.
    pub selected: Option<u32>,
    /// The variants.
    pub options: Vec<VariantOption>,
}

/// The label of alternate selector `slot` (1 to 5), or of variant group `slot`.
fn alt_label(slot: u8, grouped: bool) -> String {
    if grouped {
        format!("Variant Group {slot}")
    } else if slot == 1 {
        "Alt Variant".to_owned()
    } else {
        format!("Alt Variant {slot}")
    }
}

/// The variant drop-downs of upstream `ItemsTab`, in order: version, `PoE` 2 base, variant, and
/// alternate (1..5) or grouped variants. Drop-downs without options are left out.
#[must_use]
pub fn variant_selectors(controls: &ItemControlsMeta) -> Vec<VariantSelector> {
    let mut selectors = Vec::new();
    let mut push_control = |slot, label: &str, control: Option<&pob_build::AltVariantControl>| {
        if let Some(control) = control.filter(|control| !control.options.is_empty()) {
            selectors.push(VariantSelector {
                slot,
                label: label.to_owned(),
                selected: control.selected,
                options: control.options.clone(),
            });
        }
    };
    push_control(
        VariantSlot::Version,
        "Item version",
        controls.version.as_ref(),
    );
    push_control(
        VariantSlot::Base,
        "Base item variant",
        controls.base_variant.as_ref(),
    );
    if !controls.uses_variant_groups && !controls.variant_options.is_empty() {
        selectors.push(VariantSelector {
            slot: VariantSlot::Primary,
            label: "Primary item variant".to_owned(),
            selected: controls.selected_variant,
            options: controls.variant_options.clone(),
        });
    }
    selectors.extend(
        controls
            .alt_variants
            .iter()
            .filter(|alt| !alt.options.is_empty())
            .map(|alt| VariantSelector {
                slot: VariantSlot::Alt(alt.slot),
                label: alt_label(alt.slot, controls.uses_variant_groups),
                selected: alt.selected,
                options: alt.options.clone(),
            }),
    );
    selectors
}

/// A line of the modifier range drop-down: a modifier with a roll, a Foulborn form, or both.
#[derive(Debug, Clone, PartialEq)]
pub struct RangeLine {
    /// The text of the line.
    pub label: String,
    /// The roll of the line.
    pub roll: Option<ItemRollableMod>,
    /// The index in `ItemCraftState::foulborn` and the Foulborn form of the line.
    pub foulborn: Option<(usize, FoulbornMod)>,
}

/// The text of a Foulborn modifier as the item has it now.
fn foulborn_text(foulborn: &FoulbornMod) -> &str {
    if foulborn.active {
        &foulborn.mutated
    } else {
        &foulborn.original
    }
}

/// The lines of upstream `rangeLineList`: each modifier with a roll, and each modifier with a
/// Foulborn form. A Foulborn modifier with a roll is one line.
#[must_use]
pub fn range_lines(rolls: &[ItemRollableMod], foulborn: &[FoulbornMod]) -> Vec<RangeLine> {
    let mut lines: Vec<RangeLine> = rolls
        .iter()
        .map(|roll| RangeLine {
            label: roll.text.clone(),
            roll: Some(roll.clone()),
            foulborn: None,
        })
        .collect();
    for (index, form) in foulborn.iter().enumerate() {
        let label = foulborn_text(form);
        let position = lines
            .iter()
            .position(|line| line.foulborn.is_none() && line.label == label);
        let line = RangeLine {
            label: label.to_owned(),
            roll: position.and_then(|at| lines[at].roll.clone()),
            foulborn: Some((index, form.clone())),
        };
        match position {
            Some(at) => lines[at] = line,
            None => lines.push(line),
        }
    }
    lines
}

/// The percent, from 0 to 100, of the roll slider of a modifier with roll `range`.
#[must_use]
pub fn roll_percent(range: f64) -> f64 {
    (range.clamp(0.0, 1.0) * 100.0).round()
}
