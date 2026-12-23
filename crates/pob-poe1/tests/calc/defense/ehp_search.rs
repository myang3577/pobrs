//! The limits of the search for the number of hits to die and the maximum hit taken
//! (`data.misc` of `constants.toml`).

use pob_data_gen::constants::Poe1Constants;
use pob_poe1::calc::Poe1CalcOutput;

use crate::calc::fixtures::{START_NODE, eval_main};
use crate::{Node, Spec, TestResult, constants, data};

/// A level 1 Marauder with 66 life, hit by an enemy that deals `damage` physical damage, of which
/// a part is taken as fire damage.
fn hit_by(
    consts: &Poe1Constants,
    damage: f64,
) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    let damage = format!(r#"<Input name="enemyPhysicalDamage" number="{damage}"/>"#);
    let config = [
        r#"<Input name="enemyDamageType" string="Melee"/>"#,
        r#"<Input name="enemyCritChance" number="0"/>"#,
        damage.as_str(),
    ];
    let spec = Spec {
        config: &config,
        nodes: &[2],
        ..Spec::default()
    };
    let node = Node(
        2,
        "Shift",
        "notable",
        &["20% of Physical Damage from Hits taken as Fire Damage"],
    );
    eval_main(&data()?, consts, &spec, &[START_NODE, node])
}

/// The number of hits to die and the physical maximum hit taken with the game constants that
/// `edit` changes.
fn search(
    damage: f64,
    edit: impl FnOnce(&mut Poe1Constants),
) -> Result<[f64; 3], Box<dyn std::error::Error>> {
    let mut consts = constants()?;
    edit(&mut consts);
    let out = hit_by(&consts, damage)?;
    Ok([
        "NumberOfDamagingHits",
        "TotalEHP",
        "PhysicalMaximumHitTaken",
    ]
    .map(|key| out.stat(key)))
}

#[test]
fn hits_above_the_max_damage_of_the_search_never_kill() -> TestResult {
    let [_, ehp, _] = search(20.0, |_| {})?;
    assert!(ehp.is_finite());
    let [_, ehp, _] = search(20.0, |consts| consts.misc.ehp_calc_max_damage = 10.0)?;
    assert_eq!(ehp, f64::INFINITY);
    Ok(())
}

#[test]
fn the_search_for_the_hits_to_die_stops_after_its_iterations() -> TestResult {
    assert_eq!(search(0.5, |_| {})?[0], 101.0);
    let iterations = |consts: &mut Poe1Constants| consts.misc.ehp_calc_max_iterations_to_calc = 10;
    assert_eq!(search(0.5, iterations)?[0], 87.0);
    let faster = |consts: &mut Poe1Constants| {
        iterations(consts);
        consts.misc.ehp_calc_speed_up = 16.0;
    };
    assert_eq!(search(0.5, faster)?[0], 96.0);
    Ok(())
}

#[test]
fn the_maximum_hit_taken_has_the_smoothing_passes_of_the_constants() -> TestResult {
    assert_eq!(search(20.0, |_| {})?[2], 59.0);
    let one_pass = |consts: &mut Poe1Constants| consts.misc.max_hit_smoothing_passes = 1;
    assert_eq!(search(20.0, one_pass)?[2], 69.0);
    Ok(())
}
