//! The effect line of a check box.

use pob_build::PreviewStatDelta;

use crate::views::config_tab::effect::option_effect;

fn delta(stat: &str, before: f64, after: f64) -> PreviewStatDelta {
    PreviewStatDelta {
        stat: stat.to_owned(),
        before,
        after,
        delta: after - before,
        line: format!("{:+} {stat}", after - before),
        improved: after > before,
    }
}

/// The line, with a `!` for a loss.
fn line(deltas: &[PreviewStatDelta], on: bool) -> Option<String> {
    option_effect(deltas, on).map(|effect| {
        let loss = if effect.improved { "" } else { "!" };
        format!("{loss}{} {}", effect.change, effect.stat)
    })
}

#[test]
fn the_damage_of_the_main_skill_comes_before_the_hit_pool() {
    let deltas = [
        delta("TotalDPS", 100., 104.8),
        delta("TotalEHP", 100., 200.),
    ];
    assert_eq!(line(&deltas, false).as_deref(), Some("+4.8% damage"));
    let combined = [deltas[0].clone(), delta("CombinedDPS", 100., 90.)];
    assert_eq!(line(&combined, false).as_deref(), Some("!-10% damage"));
}

#[test]
fn an_option_that_is_on_shows_what_it_gives_and_not_what_its_removal_costs() {
    let deltas = [delta("CombinedDPS", 125., 100.)];
    assert_eq!(line(&deltas, true).as_deref(), Some("+25% damage"));
    assert_eq!(line(&deltas, false).as_deref(), Some("!-20% damage"));
}

#[test]
fn the_largest_change_of_the_hit_pool_shows_without_a_change_of_the_damage() {
    let deltas = [
        delta("TotalEHP", 100., 103.),
        delta("PhysicalMaximumHitTaken", 100., 109.8),
        delta("FireMaximumHitTaken", 100., 109.8),
        delta("Life", 100., 300.),
    ];
    assert_eq!(
        line(&deltas, false).as_deref(),
        Some("+9.8% physical max hit")
    );
    let elemental = PreviewStatDelta {
        line: "+5 Elemental Max Hit (+5.0%)".to_owned(),
        ..delta("LightningMaximumHitTaken", 100., 95.)
    };
    assert_eq!(
        line(&[elemental], false).as_deref(),
        Some("!-5% elemental max hit")
    );
}

#[test]
fn a_change_from_zero_shows_the_amount() {
    let deltas = [delta("CombinedDPS", 0., 1234.4)];
    assert_eq!(line(&deltas, false).as_deref(), Some("+1,234 damage"));
    assert_eq!(line(&deltas, true).as_deref(), Some("!-100% damage"));
}

#[test]
fn other_stats_and_changes_without_a_number_show_no_effect() {
    assert_eq!(line(&[], false), None);
    assert_eq!(line(&[delta("Life", 100., 200.)], false), None);
    let unlimited = [delta("ColdMaximumHitTaken", 100., f64::INFINITY)];
    assert_eq!(line(&unlimited, false), None);
    let tiny = [delta("CombinedDPS", 100_000., 100_001.)];
    assert_eq!(line(&tiny, false), None);
}
