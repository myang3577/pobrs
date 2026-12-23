//! `PoE` 2 multiple-choice variant node picker modal.

use gpui::{AnyElement, AppContext, Context, Entity, IntoElement, ParentElement, Subscription};
use pob_session::edit::tree_choices::TreeChoice;
use pob_session::views::tree::nodes::NodeVariantView;
use rubigo::{Button, Select, SelectEvent, SelectOption};
use rustc_hash::FxHashMap;

use super::{
    GenerationScoped, ModalContext, TargetSlot, cancel_modal_button, closeable_modal,
    populate_tooltip_select,
};

/// Disambiguates variant display labels when two variants share the same name.
#[must_use]
pub(crate) fn variant_labels(variants: &[NodeVariantView]) -> Vec<String> {
    let mut counts: FxHashMap<&str, usize> = FxHashMap::default();
    for v in variants {
        *counts.entry(v.name.as_str()).or_insert(0) += 1;
    }
    variants
        .iter()
        .map(|v| {
            if counts.get(v.name.as_str()).copied().unwrap_or(0) > 1 && !v.stats.is_empty() {
                format!("{}: {}", v.name, v.stats.join("; "))
            } else {
                v.name.clone()
            }
        })
        .collect()
}

/// Pending variant choice modal target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct VariantTarget {
    pub(crate) node_id: u32,
    pub(crate) node_name: String,
    pub(crate) variants: Vec<NodeVariantView>,
    pub(crate) path: Vec<u32>,
    pub(crate) mode: u32,
    pub(crate) generation: u64,
}

impl GenerationScoped for VariantTarget {
    fn generation(&self) -> u64 {
        self.generation
    }
}

/// State of the `Choose {nodeName}` variant modal.
pub(crate) struct VariantPickerState {
    pub(crate) target: TargetSlot<VariantTarget>,
    selected_effect: Option<u32>,
    select: Entity<Select>,
    _subscription: Subscription,
}

impl VariantPickerState {
    /// Creates the variant picker state.
    pub(crate) fn new<V: 'static>(access: fn(&mut V) -> &mut Self, cx: &mut Context<V>) -> Self {
        let select =
            cx.new(|cx| Select::new("variant-picker-select", Vec::new(), cx).aria_label("Variant"));
        let subscription = cx.subscribe(&select, move |view, _, event, cx| {
            if let SelectEvent::Change(index) = *event {
                let state = access(view);
                if let Some(target) = state.target.get()
                    && let Some(variant) = target.variants.get(index)
                {
                    state.selected_effect = Some(variant.effect_id);
                    cx.notify();
                }
            }
        });
        Self {
            target: TargetSlot::default(),
            selected_effect: None,
            select,
            _subscription: subscription,
        }
    }

    /// Opens the modal for `target`, preselecting `chosen_effect` (or the first variant).
    pub(crate) fn open(
        &mut self,
        target: VariantTarget,
        chosen_effect: Option<u32>,
        cx: &mut gpui::App,
    ) {
        let labels = variant_labels(&target.variants);
        let initial = chosen_effect
            .filter(|id| target.variants.iter().any(|v| v.effect_id == *id))
            .or_else(|| target.variants.first().map(|v| v.effect_id));
        let selected_ix =
            initial.and_then(|id| target.variants.iter().position(|v| v.effect_id == id));
        populate_tooltip_select(
            &self.select,
            target
                .variants
                .iter()
                .zip(labels)
                .map(|(v, label)| (SelectOption::new(label), v.stats.as_slice())),
            selected_ix,
            cx,
        );
        self.selected_effect = initial;
        self.target.open(target);
    }

    /// Renders the `Choose {nodeName}` modal when open.
    pub(crate) fn render<V: 'static>(
        &self,
        modal: ModalContext<'_, '_, V, Self>,
    ) -> Option<AnyElement> {
        let target = self.target.get()?.clone();
        let selected = self.selected_effect;
        let access = modal.access;
        let close = |s: &mut Self| s.target.close();
        let alloc_entity = modal.cx.entity().downgrade();
        let alloc_session = modal.session.clone();

        Some(
            closeable_modal(
                "variant-picker-modal",
                format!("Choose {}", target.node_name),
                false,
                access,
                close,
                modal.cx,
            )
            .child(self.select.clone())
            .footer(
                Button::new("variant-picker-allocate", "Allocate")
                    .disabled(selected.is_none())
                    .on_click(move |_, _, cx| {
                        let Some(effect_id) = selected else {
                            return;
                        };
                        let choice = TreeChoice::NodeVariant {
                            node_id: target.node_id,
                            effect_id,
                            path: target.path.clone(),
                            weapon_set: target.mode,
                        };
                        let _ = alloc_entity.update(cx, |view, cx| {
                            access(view).target.close();
                            cx.notify();
                        });
                        alloc_session.update(cx, |session, cx| {
                            session.make_tree_choice(choice, cx);
                        });
                    }),
            )
            .footer(cancel_modal_button(
                "variant-picker-cancel",
                access,
                close,
                modal.cx,
            ))
            .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use pob_session::views::tree::nodes::NodeVariantView;

    use super::variant_labels;

    #[test]
    fn disambiguates_duplicate_variant_names_with_stats() {
        let variants = vec![
            NodeVariantView {
                effect_id: 1,
                name: "Blessing".to_owned(),
                stats: vec!["+10% Fire Damage".to_owned()],
                reminder_text: Vec::new(),
                unsupported_lines: Vec::new(),
            },
            NodeVariantView {
                effect_id: 2,
                name: "Blessing".to_owned(),
                stats: vec!["+10% Cold Damage".to_owned()],
                reminder_text: Vec::new(),
                unsupported_lines: Vec::new(),
            },
            NodeVariantView {
                effect_id: 3,
                name: "Unique".to_owned(),
                stats: vec!["+5% Speed".to_owned()],
                reminder_text: Vec::new(),
                unsupported_lines: Vec::new(),
            },
        ];
        assert_eq!(
            variant_labels(&variants),
            vec![
                "Blessing: +10% Fire Damage",
                "Blessing: +10% Cold Damage",
                "Unique",
            ]
        );
    }
}
