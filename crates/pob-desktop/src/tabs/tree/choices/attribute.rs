//! `PoE` 2 attribute node picker modal.

use gpui::{
    AnyElement, AppContext, Context, Entity, IntoElement, ParentElement, Styled, Subscription, div,
};
use pob_build::PassiveAttribute;
use pob_session::edit::tree_choices::TreeChoice;
use pob_session::views::tree::nodes::AttributeOptionView;
use pob_tree_model::scene::NodeSet;
use rubigo::{Button, Select, SelectEntry, SelectEvent, Theme};

use super::{
    GenerationScoped, ModalContext, TargetSlot, allocate_path_or_node, cancel_modal_button,
    closeable_modal,
};

/// Filters `options` to those unlocked by `allocated`.
#[must_use]
pub(crate) fn unlocked_attributes(
    options: &[AttributeOptionView],
    allocated: &NodeSet,
) -> Vec<PassiveAttribute> {
    options
        .iter()
        .filter(|opt| {
            opt.unlocked_by.is_empty() || opt.unlocked_by.iter().any(|id| allocated.contains(id))
        })
        .map(|opt| opt.attribute)
        .collect()
}

/// Pending attribute node allocation target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AttributeTarget {
    pub(crate) node_id: u32,
    pub(crate) path: Vec<u32>,
    pub(crate) mode: u32,
    pub(crate) generation: u64,
}

impl GenerationScoped for AttributeTarget {
    fn generation(&self) -> u64 {
        self.generation
    }
}

/// State of the `Choose Attribute` modal and last used path attribute.
pub(crate) struct AttributePickerState {
    pub(crate) target: TargetSlot<AttributeTarget>,
    options: Vec<PassiveAttribute>,
    selected: Option<PassiveAttribute>,
    path_attribute: PassiveAttribute,
    select: Entity<Select>,
    _subscription: Subscription,
}

impl AttributePickerState {
    /// Creates the attribute picker state.
    pub(crate) fn new<V: 'static>(access: fn(&mut V) -> &mut Self, cx: &mut Context<V>) -> Self {
        let select = cx.new(|cx| {
            Select::new("attribute-picker-select", Vec::new(), cx).aria_label("Attribute")
        });
        let subscription = cx.subscribe(&select, move |view, _, event, cx| {
            if let SelectEvent::Change(index) = *event {
                let state = access(view);
                state.selected = state.options.get(index).copied();
                cx.notify();
            }
        });
        Self {
            target: TargetSlot::default(),
            options: Vec::new(),
            selected: None,
            path_attribute: PassiveAttribute::Strength,
            select,
            _subscription: subscription,
        }
    }

    pub(crate) fn set_path_attribute(&mut self, attr: PassiveAttribute) {
        self.path_attribute = attr;
    }

    /// Opens the modal for `target` with the currently `unlocked` options.
    pub(crate) fn open(
        &mut self,
        target: AttributeTarget,
        unlocked: Vec<PassiveAttribute>,
        cx: &mut gpui::App,
    ) {
        let initial = if unlocked.contains(&self.path_attribute) {
            Some(self.path_attribute)
        } else {
            unlocked.first().copied()
        };
        let selected_ix = initial.and_then(|attr| unlocked.iter().position(|&a| a == attr));
        let entries = unlocked
            .iter()
            .map(|attr| SelectEntry::option(attr.name()))
            .collect();
        self.select.update(cx, |select, cx| {
            select.set_entries(entries, cx);
            select.set_selected(selected_ix, cx);
        });
        self.options = unlocked;
        self.selected = initial;
        self.target.open(target);
    }

    /// Renders the `Choose Attribute` modal when open.
    pub(crate) fn render<V: 'static>(
        &self,
        modal: ModalContext<'_, '_, V, Self>,
    ) -> Option<AnyElement> {
        let &AttributeTarget { node_id, mode, .. } = self.target.get()?;
        let path = self.target.get()?.path.clone();
        let selected = self.selected;
        let access = modal.access;
        let alloc_entity = modal.cx.entity().downgrade();
        let alloc_session = modal.session.clone();
        let close = |s: &mut Self| s.target.close();

        Some(
            closeable_modal(
                "attribute-picker-modal",
                "Choose Attribute",
                false,
                access,
                close,
                modal.cx,
            )
            .child(self.select.clone())
            .child(render_attribute_tips(Theme::get(modal.cx)))
            .footer(
                Button::new("attribute-picker-allocate", "Allocate")
                    .disabled(selected.is_none())
                    .on_click(move |_, _, cx| {
                        let Some(attribute) = selected else {
                            return;
                        };
                        let path = path.clone();
                        let _ = alloc_entity.update(cx, |view, cx| {
                            let state = access(view);
                            state.path_attribute = attribute;
                            state.target.close();
                            cx.notify();
                        });
                        alloc_session.update(cx, |session, cx| {
                            session.make_tree_choice(TreeChoice::PathAttribute { attribute }, cx);
                            allocate_path_or_node(session, node_id, path, mode, cx);
                        });
                    }),
            )
            .footer(cancel_modal_button(
                "attribute-picker-cancel",
                access,
                close,
                modal.cx,
            ))
            .into_any_element(),
        )
    }
}

fn render_attribute_tips(theme: &Theme) -> impl IntoElement {
    div()
        .text_size(theme.text.small)
        .text_color(theme.colors.text_muted)
        .child("Right-click an attribute node to choose its attribute in its menu.")
}

#[cfg(test)]
mod tests {
    use pob_build::PassiveAttribute;
    use pob_session::views::tree::nodes::AttributeOptionView;
    use pob_tree_model::scene::NodeSet;

    use super::unlocked_attributes;

    #[test]
    fn filters_unlocked_attributes() {
        let options = vec![
            AttributeOptionView {
                attribute: PassiveAttribute::Strength,
                unlocked_by: Vec::new(),
            },
            AttributeOptionView {
                attribute: PassiveAttribute::Dexterity,
                unlocked_by: Vec::new(),
            },
            AttributeOptionView {
                attribute: PassiveAttribute::Damage,
                unlocked_by: vec![999],
            },
        ];
        let empty = NodeSet::default();
        assert_eq!(
            unlocked_attributes(&options, &empty),
            vec![PassiveAttribute::Strength, PassiveAttribute::Dexterity]
        );
        let mut with_unlock = NodeSet::default();
        with_unlock.insert(999);
        assert_eq!(unlocked_attributes(&options, &with_unlock).len(), 3);
    }
}
