//! Shift traces.

use pob_core::Game;

use super::{kinds_graph, locked_graph, path};
use crate::layout::{NodeStyle, TreeGraph};
use crate::path::{Trace, accepts_trace_click, is_tracing, trace_ends_at};

/// Allocated 1. Chain 1-2-3-4, a side branch 2-5-4, and the mastery 6 next to 3 and 7.
fn trace_graph() -> TreeGraph {
    let nodes: Vec<_> = (1..=7)
        .map(|id| {
            let kind = if id == 6 {
                NodeStyle::Mastery
            } else {
                NodeStyle::Normal
            };
            (id, kind)
        })
        .collect();
    kinds_graph(
        &nodes,
        &[(1, 2), (2, 3), (3, 4), (2, 5), (5, 4), (3, 6), (6, 7)],
    )
}

/// The shortest path to each node. Another allocated node is next to 7.
fn path_to(id: u32) -> Option<Vec<u32>> {
    match id {
        1 => Some(Vec::new()),
        2 => Some(vec![2]),
        3 => Some(vec![2, 3]),
        4 => Some(vec![2, 3, 4]),
        5 => Some(vec![2, 5]),
        6 => Some(vec![2, 3, 6]),
        7 => Some(vec![7]),
        _ => None,
    }
}

fn hover_all(hovers: &[Option<u32>]) -> Trace {
    let graph = trace_graph();
    let mut trace = Trace::default();
    for &hover in hovers {
        trace.step(hover, &graph, path_to);
    }
    trace
}

fn hover_ids(ids: &[u32]) -> Trace {
    let hovers: Vec<_> = ids.iter().copied().map(Some).collect();
    hover_all(&hovers)
}

#[test]
fn starts_with_the_shortest_path_to_the_first_hovered_node() {
    assert_eq!(hover_ids(&[3]).nodes, [2, 3]);
    // An allocated node has no path, so the next hover starts the trace.
    assert_eq!(hover_ids(&[1, 5]).nodes, [2, 5]);
}

#[test]
fn adds_a_node_next_to_the_last_traced_node_for_a_longer_route() {
    let trace = hover_ids(&[5, 4, 3]);
    assert_eq!(trace.nodes, [2, 5, 4, 3]);
    assert!(!trace.rejected);
}

#[test]
fn moves_a_traced_node_to_the_end_on_a_new_hover_from_a_neighbor() {
    assert_eq!(hover_ids(&[3, 4, 5, 2]).nodes, [3, 4, 5, 2]);
}

#[test]
fn rejects_a_node_that_is_not_next_to_the_last_traced_node() {
    let trace = hover_ids(&[2, 4]);
    assert_eq!(trace.nodes, [2]);
    assert!(trace.rejected);
    assert!(!hover_all(&[Some(2), Some(4), None]).rejected);
}

#[test]
fn ends_the_trace_at_a_mastery_and_rejects_unreachable_nodes() {
    let trace = hover_ids(&[3, 6, 7]);
    assert_eq!(trace.nodes, [2, 3, 6]);
    assert!(trace.rejected);
    assert!(hover_ids(&[9]).rejected);
}

#[test]
fn does_not_reach_a_locked_node() {
    let graph = locked_graph();
    let mut trace = Trace::default();
    for hover in [3, 2] {
        trace.step(Some(hover), &graph, |id| path(&graph, id, &[1]));
    }
    assert_eq!(trace.nodes, [4, 5, 3]);
    assert!(trace.rejected);
}

#[test]
fn traces_with_shift_and_takes_only_clicks_on_its_end() {
    assert!(is_tracing(Game::Poe1, true, true));
    assert!(is_tracing(Game::Poe2, true, false));
    // Ctrl+Shift-click picks a weapon set in `PoE` 2.
    assert!(!is_tracing(Game::Poe2, true, true));
    assert!(!is_tracing(Game::Poe1, false, false));

    let trace = [2, 3];
    assert!(accepts_trace_click(None, 4));
    assert!(accepts_trace_click(Some(&[]), 4));
    assert!(accepts_trace_click(Some(&trace), 3));
    assert!(!accepts_trace_click(Some(&trace), 2));
    assert!(trace_ends_at(Some(&trace), 3));
    assert!(!trace_ends_at(Some(&trace), 2));
    assert!(!trace_ends_at(None, 3));
}
