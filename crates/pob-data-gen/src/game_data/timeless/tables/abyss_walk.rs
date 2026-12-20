//! The passives that an Abyss jewel changes: a random walk from the jewel socket, and for Zorath a
//! random walk in each ascendancy (port of `AbyssTreeManager.cs` and
//! `AbyssAscendancyManager.cs`).

use std::collections::{BTreeSet, HashSet};

use super::rng::{PassiveRng, SingleSeedRng};
use super::tree::{Passive, PassiveTree};

/// The number of passives that the socket walk visits.
pub(super) const ABYSS_SIZE: u8 = 60;

/// A passive in the walk frontier and its weight.
struct Weighted<'p> {
    passive: &'p Passive,
    weight: u32,
}

/// The weight of a passive in the walk frontier.
const fn walk_weight(passive: &Passive) -> u32 {
    if passive.cluster {
        5
    } else if passive.notable {
        25
    } else if passive.attribute {
        1
    } else {
        5
    }
}

/// Removes the frontier passive that a roll below the total weight falls on.
fn take_weighted<'p>(frontier: &mut Vec<Weighted<'p>>, mut roll: u32) -> Option<Weighted<'p>> {
    let position = frontier.iter().position(|entry| {
        if entry.weight > roll {
            return true;
        }
        roll -= entry.weight;
        false
    })?;
    Some(frontier.remove(position))
}

/// Adds the connections of `passive` that the walk has not visited to the frontier, and returns
/// their weight. Masteries and class starts stop the walk. Hidden connectors take part in it but
/// are never changed.
fn add_connections<'p>(
    tree: &'p PassiveTree,
    passive: &Passive,
    visited: &mut HashSet<u32>,
    frontier: &mut Vec<Weighted<'p>>,
) -> u32 {
    let mut added = 0;
    for id in passive.in_edges.iter().chain(&passive.out_edges) {
        if !visited.insert(*id) {
            continue;
        }
        if let Some(connected) = tree
            .get(*id)
            .filter(|connected| !connected.mastery && !connected.class_start)
        {
            let weight = walk_weight(connected);
            frontier.push(Weighted {
                passive: connected,
                weight,
            });
            added += weight;
        }
    }
    added
}

/// The passives that an Abyss jewel in `socket` changes (`SelectAffectedPassives`). Each step
/// takes a frontier passive by weight and adds its connections to the frontier.
pub(super) fn socket_walk<'p>(
    tree: &'p PassiveTree,
    socket: &'p Passive,
    seed: u32,
) -> Vec<&'p Passive> {
    let mut rng = PassiveRng::new(socket.id, seed);
    let mut frontier = vec![Weighted {
        passive: socket,
        weight: 1,
    }];
    let mut visited = HashSet::new();
    let mut affected = Vec::with_capacity(usize::from(ABYSS_SIZE));
    let mut total_weight = 1_u32;
    for _ in 0..ABYSS_SIZE {
        if frontier.is_empty() {
            break;
        }
        let roll = rng.below(total_weight);
        let Some(selected) = take_weighted(&mut frontier, roll) else {
            break;
        };
        total_weight -= selected.weight;
        total_weight += add_connections(tree, selected.passive, &mut visited, &mut frontier);
        if selected.passive.is_abyss_transformable() {
            affected.push(selected.passive);
        }
    }
    affected
}

/// The passive of the character start that an ascendancy start connects to.
fn class_start<'p>(tree: &'p PassiveTree, passive: &Passive) -> Option<&'p Passive> {
    passive
        .in_edges
        .iter()
        .chain(&passive.out_edges)
        .filter_map(|id| tree.get(*id))
        .find(|connected| connected.class_start)
}

/// The ascendancies that the Zorath walk supports: those with a passive that connects to a
/// character start, by name (`GetSupportedAscendancies`).
pub(super) fn ascendancies(tree: &PassiveTree) -> Vec<&str> {
    let names: BTreeSet<&str> = tree
        .passives()
        .iter()
        .filter(|passive| passive.is_ascendancy() && class_start(tree, passive).is_some())
        .map(|passive| passive.ascendancy.as_str())
        .collect();
    names.into_iter().collect()
}

/// A notable that the ascendancy walk can change.
const fn is_walk_notable(passive: &Passive) -> bool {
    passive.notable
        && passive.granted_passive_points == 0
        && !passive.proxy
        && !passive.mastery
        && !passive.jewel_socket
        && !passive.blighted
        && !passive.just_icon
        && !passive.ascendancy_start
        && !passive.multiple_choice
        && !passive.multiple_choice_option
}

/// Adds the connections of `selected` in the ascendancy that the walk has not visited to the
/// frontier, and the walk notables among them to `affected`. The client takes the incoming, then
/// the outgoing connections, in export order.
fn visit_ascendancy<'p>(
    tree: &'p PassiveTree,
    ascendancy: &str,
    selected: &Passive,
    visited: &mut HashSet<u32>,
    frontier: &mut Vec<&'p Passive>,
    affected: &mut Vec<&'p Passive>,
) {
    for id in selected.in_edges.iter().chain(&selected.out_edges) {
        if !visited.insert(*id) {
            continue;
        }
        let Some(connected) = tree
            .get(*id)
            .filter(|connected| connected.ascendancy == ascendancy)
        else {
            continue;
        };
        if is_walk_notable(connected) {
            affected.push(connected);
        }
        frontier.push(connected);
    }
}

/// The ascendancy notable that Zorath changes (`SelectAffectedNotables` with one notable). The
/// walk starts from the character start and the ascendancy start, in this order.
pub(super) fn ascendancy_walk<'p>(
    tree: &'p PassiveTree,
    ascendancy: &str,
    seed: u32,
) -> Vec<&'p Passive> {
    let Some((start, class)) = tree.passives().iter().find_map(|passive| {
        (passive.ascendancy == ascendancy)
            .then(|| class_start(tree, passive))
            .flatten()
            .map(|class| (passive, class))
    }) else {
        return Vec::new();
    };
    let mut rng = SingleSeedRng::new(seed);
    let mut frontier = vec![class, start];
    let mut visited = HashSet::from([class.id, start.id]);
    let mut affected = Vec::new();
    while !frontier.is_empty() && affected.is_empty() {
        let position = if frontier.len() == 1 {
            0
        } else {
            let len = u32::try_from(frontier.len()).unwrap_or(u32::MAX);
            usize::try_from(rng.below(len)).unwrap_or(0)
        };
        let selected = frontier.remove(position);
        visit_ascendancy(
            tree,
            ascendancy,
            selected,
            &mut visited,
            &mut frontier,
            &mut affected,
        );
    }
    affected
}
