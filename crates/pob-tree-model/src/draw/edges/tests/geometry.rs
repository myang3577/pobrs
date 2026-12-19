//! The placement of connector art: tiles along straight edges and quarters along orbits.

use std::f64::consts::{FRAC_PI_2, PI};

use super::super::connector::{
    ConnectorEdge, ConnectorState, Connectors, arc_segments, orbit_rotation,
};
use super::{TestResult, close, orbits, poe1_art, straights};
use crate::camera::Camera;
use crate::geometry::Point;
use crate::layout::OrbitArc;

/// The camera of the tests: scale `scale`, the tree origin at the view center.
fn camera(scale: f64) -> Camera {
    Camera {
        scale,
        offset: Point::new(400.0, 300.0),
    }
}

/// An unallocated edge of the `PoE` 1 art.
fn input(from: Point, to: Point, arc: Option<OrbitArc>) -> ConnectorEdge<'static> {
    ConnectorEdge {
        from,
        to,
        arc,
        art: "",
        state: ConnectorState::Normal,
        tint: None,
    }
}

/// An unallocated edge of the `PoE` 1 art along the orbit of `radius` around the tree origin.
fn orbit_input(radius: f64, from: Point, to: Point) -> ConnectorEdge<'static> {
    let arc = OrbitArc {
        center: Point::default(),
        radius,
    };
    input(from, to, Some(arc))
}

#[test]
fn keeps_an_arc_of_a_quarter_turn_whole_and_splits_a_larger_arc() {
    let center = Point::default();
    let right = Point::new(100.0, 0.0);
    let parts: Vec<_> = arc_segments(center, right, Point::new(0.0, 100.0)).collect();
    assert_eq!(parts.len(), 1);
    let parts: Vec<_> = arc_segments(center, right, Point::new(-86.6, 50.0)).collect();
    let [(start, middle), (next, end)] = parts[..] else {
        return assert_eq!(parts.len(), 2);
    };
    assert!(close(middle, next) && start < middle && middle < end);
    assert!(end - start > FRAC_PI_2);
    // An counterclockwise arc becomes the same clockwise part.
    let back: Vec<_> = arc_segments(center, Point::new(0.0, 100.0), right).collect();
    assert_eq!(back, [(0.0, FRAC_PI_2)]);
}

#[test]
fn turns_straight_art_along_the_edge_and_sizes_its_tiles() -> TestResult {
    let art = poe1_art()?;
    let mut connectors = Connectors::new(&art, camera(0.5));
    let mut out = Vec::new();
    let edge = input(Point::default(), Point::new(0.0, 100.0), None);
    assert!(connectors.push(&mut out, &edge));
    let [line] = straights(&out)[..] else {
        return Err("one straight connector".into());
    };
    assert_eq!((line.from, line.to), (edge.from, edge.to));
    assert!(close(line.tile_length, 550.0 * 1.33 * 0.5));
    assert!(close(line.thickness, 13.0 * 2.66 * 0.5));
    assert!(close(line.source.y, 562.0));
    Ok(())
}

#[test]
fn keeps_straight_art_visible_when_zoomed_far_out() -> TestResult {
    let art = poe1_art()?;
    let mut connectors = Connectors::new(&art, camera(0.01));
    let mut out = Vec::new();
    let edge = input(Point::default(), Point::new(5.0, 0.0), None);
    assert!(connectors.push(&mut out, &edge));
    let thickness: Vec<f64> = straights(&out).iter().map(|line| line.thickness).collect();
    assert_eq!(thickness, [0.75]);
    // An edge of no length draws nothing, and does not fall back to a stroke.
    let empty = input(Point::default(), Point::default(), None);
    assert!(connectors.push(&mut out, &empty));
    assert_eq!(out.len(), 1);
    Ok(())
}

#[test]
fn clips_orbit_art_to_the_ring_and_turns_it_onto_the_arc() -> TestResult {
    let art = poe1_art()?;
    let mut connectors = Connectors::new(&art, camera(0.5));
    let mut out = Vec::new();
    let edge = orbit_input(162.0, Point::new(400.0, 219.0), Point::new(481.0, 300.0));
    assert!(connectors.push(&mut out, &edge));
    let [orbit] = orbits(&out)[..] else {
        return Err("one orbit connector".into());
    };
    assert_eq!(orbit.center, Point::new(400.0, 300.0));
    assert!(close(orbit.start_angle, -FRAC_PI_2) && close(orbit.end_angle, 0.0));
    assert!(close(orbit.rotation, orbit_rotation(-FRAC_PI_2, 0.0)));
    // The middle of the art, at 1.25 pi, turns onto the middle of the arc, at -0.25 pi.
    assert!(close(orbit.rotation, -1.5 * PI));
    let outer = 70.0 * 2.66;
    assert!(close(orbit.outer_radius, outer * 0.5));
    // The half band is the art outside the orbit, at least 20 tree units.
    assert!(close(orbit.inner_radius, (162.0 - (outer - 162.0)) * 0.5));
    assert!(close(orbit.source.y, 1029.0));
    Ok(())
}

#[test]
fn falls_back_for_an_orbit_that_is_not_in_the_tree_constants() -> TestResult {
    let art = poe1_art()?;
    let mut connectors = Connectors::new(&art, camera(0.5));
    let mut out = Vec::new();
    let edge = orbit_input(251.0, Point::new(400.0, 175.0), Point::new(525.0, 300.0));
    assert!(!connectors.push(&mut out, &edge));
    // Orbit 3 has no art in the fixture.
    let edge = orbit_input(335.0, Point::new(400.0, 132.5), Point::new(567.5, 300.0));
    assert!(!connectors.push(&mut out, &edge));
    assert_eq!(out.len(), 0);
    Ok(())
}
