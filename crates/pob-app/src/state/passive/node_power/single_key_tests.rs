use pob_core::build_xml::{NodeOverride, TreeSpec, Unmodelled};
use pob_core::tree_annotations::{JewelRadiusHighlight, PassiveTreeAnnotations};
use pob_data_gen::tree::NodeKind;

use super::paths::NodeInfo;
use super::single_key::KeySource;

const LIFE: &[String] = &[];

fn small(stats: &[String]) -> NodeInfo<'_> {
    NodeInfo {
        kind: NodeKind::Normal,
        ascendancy: None,
        name: "Life",
        stats,
        unlock_nodes: &[],
    }
}

fn radius(nodes: Vec<u32>) -> JewelRadiusHighlight {
    JewelRadiusHighlight {
        socket_id: 100,
        item_name: "Jewel".to_owned(),
        inner_radius: 0.0,
        outer_radius: 1.0,
        increased: false,
        affected_nodes: nodes,
    }
}

#[test]
fn nodes_with_the_same_stats_share_a_key_unless_a_jewel_changes_one() {
    let stats = ["+10 to maximum Life".to_owned()];
    let annotations = PassiveTreeAnnotations {
        jewel_radii: vec![radius(vec![2])],
        ..PassiveTreeAnnotations::default()
    };
    let mut spec = TreeSpec::default();
    spec.overrides.push(NodeOverride {
        node_id: 3,
        name: None,
        icon: None,
        active_effect_image: None,
        lines: Vec::new(),
        unmodelled: Unmodelled::default(),
    });
    let keys = KeySource::new(&annotations, &spec);
    let key = |id| keys.key(id, small(&stats), None, false);

    assert_eq!(key(1), key(4));
    // Node 2 is in the radius of a jewel, and a tattoo changes node 3.
    assert_ne!(key(1), key(2));
    assert_ne!(key(1), key(3));
    // Removing a node is another change than adding it.
    assert_ne!(key(1), keys.key(1, small(&stats), None, true));
    assert_ne!(key(1), keys.key(1, small(LIFE), None, false));
}

#[test]
fn mastery_effects_key_by_the_mastery_and_the_effect() {
    let keys = KeySource::new(&PassiveTreeAnnotations::default(), &TreeSpec::default());
    let mastery = |name| NodeInfo {
        kind: NodeKind::Mastery,
        ascendancy: None,
        name,
        stats: LIFE,
        unlock_nodes: &[],
    };
    let effect = ["+50 to maximum Life".to_owned()];
    let other = ["+20 to maximum Life".to_owned()];

    let life = keys.key(5, mastery("Life Mastery"), Some(&effect), false);
    assert_eq!(
        life,
        keys.key(6, mastery("Life Mastery"), Some(&effect), false)
    );
    assert_ne!(
        life,
        keys.key(6, mastery("Life Mastery"), Some(&other), false)
    );
    assert_ne!(
        life,
        keys.key(6, mastery("Armour Mastery"), Some(&effect), false)
    );
}
