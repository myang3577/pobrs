//! The attributes that a `PoE` 2 attribute node can give.

use pob_session::views::tree::nodes::AttributeOptionView;
use pob_tree_model::scene::NodeSet;

/// Filters `options` to those unlocked by `allocated`.
pub(crate) fn unlocked_attributes<'a>(
    options: &'a [AttributeOptionView],
    allocated: &'a NodeSet,
) -> impl Iterator<Item = &'a AttributeOptionView> {
    options.iter().filter(|option| {
        option.unlocked_by.is_empty() || option.unlocked_by.iter().any(|id| allocated.contains(id))
    })
}

#[cfg(test)]
mod tests {
    use pob_build::PassiveAttribute;
    use pob_session::views::tree::nodes::AttributeOptionView;
    use pob_tree_model::scene::NodeSet;

    use super::unlocked_attributes;

    #[test]
    fn filters_unlocked_attributes() {
        let option = |attribute, unlocked_by| AttributeOptionView {
            attribute,
            stats: Vec::new(),
            unlocked_by,
        };
        let options = [
            option(PassiveAttribute::Strength, Vec::new()),
            option(PassiveAttribute::Dexterity, Vec::new()),
            option(PassiveAttribute::Damage, vec![999]),
        ];
        let names = |allocated: &NodeSet| -> Vec<PassiveAttribute> {
            unlocked_attributes(&options, allocated)
                .map(|option| option.attribute)
                .collect()
        };
        let mut allocated = NodeSet::default();
        assert_eq!(
            names(&allocated),
            [PassiveAttribute::Strength, PassiveAttribute::Dexterity]
        );
        allocated.insert(999);
        assert_eq!(names(&allocated).len(), 3);
    }
}
