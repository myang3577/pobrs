//! `PoE` 2 attribute node picker modal, attribute cycling, and held-key shortcuts (`1`/`I`,
//! `2`/`S`, `3`/`D`).

use gpui::{
    AnyElement, AppContext, Context, Entity, IntoElement, ParentElement, Styled, Subscription, div,
    px,
};
use pob_app::PassiveAttribute;
use pob_tree_model::scene::NodeSet;
use pob_workbench::edit::tree_choices::TreeChoice;
use pob_workbench::views::tree::nodes::AttributeOptionView;
use rubigo::{Button, Select, SelectEntry, SelectEvent, Theme};

use super::{
    GenerationScoped, ModalContext, TargetSlot, allocate_path_or_node, cancel_modal_button,
    closeable_modal,
};

/// Display label of a [`PassiveAttribute`].
#[must_use]
pub(crate) const fn attribute_label(attribute: PassiveAttribute) -> &'static str {
    match attribute {
        PassiveAttribute::Strength => "Strength",
        PassiveAttribute::Dexterity => "Dexterity",
        PassiveAttribute::Intelligence => "Intelligence",
        PassiveAttribute::Damage => "Damage",
        PassiveAttribute::Defences => "Defences",
        PassiveAttribute::CostEfficiency => "Cost Efficiency",
    }
}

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

/// Returns the next unlocked attribute after `current_name` (wrapping around), or `None` when
/// `current_name` does not match any unlocked option.
#[must_use]
pub(crate) fn next_attribute(
    unlocked: &[PassiveAttribute],
    current_name: &str,
) -> Option<PassiveAttribute> {
    let idx = unlocked
        .iter()
        .position(|&attr| attribute_label(attr) == current_name)?;
    unlocked.get((idx + 1) % unlocked.len()).copied()
}

/// Tracks held `PoE` 2 attribute hotkeys (`1`/`i` Intelligence, `2`/`s` Strength, `3`/`d`
/// Dexterity).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct HeldAttributeKeys {
    strength: bool,
    dexterity: bool,
    intelligence: bool,
}

impl HeldAttributeKeys {
    /// Updates held state from a key down/up event (`key` lowercased).
    pub(crate) fn set_key(&mut self, key: &str, down: bool) {
        match key {
            "1" | "i" => self.intelligence = down,
            "2" | "s" => self.strength = down,
            "3" | "d" => self.dexterity = down,
            _ => {}
        }
    }

    /// Clears all held keys (on focus loss / window deactivation).
    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    /// Active held attribute with precedence Strength > Dexterity > Intelligence.
    #[must_use]
    pub(crate) const fn active(&self) -> Option<PassiveAttribute> {
        if self.strength {
            Some(PassiveAttribute::Strength)
        } else if self.dexterity {
            Some(PassiveAttribute::Dexterity)
        } else if self.intelligence {
            Some(PassiveAttribute::Intelligence)
        } else {
            None
        }
    }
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

    #[must_use]
    pub(crate) const fn path_attribute(&self) -> PassiveAttribute {
        self.path_attribute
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
            .map(|&attr| SelectEntry::option(attribute_label(attr)))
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
        let alloc_store = modal.store.clone();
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
                        alloc_store.update(cx, |store, cx| {
                            store.make_tree_choice(TreeChoice::PathAttribute { attribute }, cx);
                            allocate_path_or_node(store, node_id, path, mode, cx);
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
        .flex()
        .flex_col()
        .gap(px(4.))
        .text_size(theme.text.small)
        .text_color(theme.colors.text_muted)
        .child(
            div()
                .flex()
                .flex_col()
                .child("You can switch attributes quicker by holding hotkeys while allocating:")
                .child("\"1\" or \"I\" for Intelligence, \"2\" or \"S\" for Strength, \"3\" or \"D\" for Dexterity"),
        )
        .child(div().child(
            "Right-click an allocated node to toggle attribute types or to set an unallocated node to your last used attribute",
        ))
}

#[cfg(test)]
mod tests {
    use pob_app::PassiveAttribute;
    use pob_tree_model::scene::NodeSet;
    use pob_workbench::views::tree::nodes::AttributeOptionView;

    use super::{HeldAttributeKeys, next_attribute, unlocked_attributes};

    #[test]
    fn filters_unlocked_attributes_and_wraps_next_attribute() {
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
        let unlocked = unlocked_attributes(&options, &with_unlock);
        assert_eq!(unlocked.len(), 3);
        assert_eq!(
            next_attribute(&unlocked, "Strength"),
            Some(PassiveAttribute::Dexterity)
        );
        assert_eq!(
            next_attribute(&unlocked, "Damage"),
            Some(PassiveAttribute::Strength)
        );
    }

    #[test]
    fn resolves_held_attribute_hotkey_precedence() {
        let mut keys = HeldAttributeKeys::default();
        assert_eq!(keys.active(), None);
        keys.set_key("i", true);
        assert_eq!(keys.active(), Some(PassiveAttribute::Intelligence));
        keys.set_key("d", true);
        assert_eq!(keys.active(), Some(PassiveAttribute::Dexterity));
        keys.set_key("2", true);
        assert_eq!(keys.active(), Some(PassiveAttribute::Strength));
        keys.clear();
        assert_eq!(keys.active(), None);
    }
}
