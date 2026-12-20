use super::{ChargeTicks, FlaskSums, RecoverySums};
use crate::item::consumable::{FlaskData, FlaskResource, StatLine};

fn sums() -> FlaskSums {
    FlaskSums {
        duration_inc: 0.0,
        effect_inc: 0.0,
        rate_inc: 0.0,
        life: RecoverySums::default(),
        mana: RecoverySums::default(),
        life_more_low_life: 1.0,
        life_does_not_apply: false,
        energy_shield_rate_mod: 1.0,
        full_life: false,
        charges_used_inc: 0.0,
        charges_gained_inc: 0.0,
        charges_generated: 0.0,
        charges_per_empty_flask: 0.0,
        charges_on_ward_break: 0.0,
        chance_not_to_consume: 0.0,
        ticks: ChargeTicks::Ticked,
    }
}

fn flask(life: Option<f64>) -> FlaskData {
    FlaskData {
        life: life.map(|base| FlaskResource {
            base,
            effect_not_removed: false,
        }),
        mana: None,
        instant_perc: 0.0,
        duration: 4.0,
        charges_max: 60.0,
        charges_used: 30.0,
        gain_mod: 1.0,
        gain_base: 0.0,
        gain_inc: 0.0,
        effect_inc: 0.0,
        life_additional: 0.0,
        is_magic: false,
        is_iron: false,
    }
}

fn texts(sums: &FlaskSums, data: &FlaskData) -> Vec<String> {
    sums.stats(data).lines.iter().map(StatLine::text).collect()
}

#[test]
fn a_life_flask_shows_its_recovery_with_the_modifiers_of_the_build() {
    let mut sums = sums();
    sums.life.inc = 50.0;
    sums.charges_used_inc = -20.0;
    assert_eq!(
        texts(&sums, &flask(Some(1000.0))),
        [
            "Life recovered: 1,500 over 4.00s",
            "Charges used: 24 of 60 (2 uses)"
        ]
    );
}

#[test]
fn a_life_flask_without_changes_shows_no_recovery_line() {
    assert_eq!(texts(&sums(), &flask(Some(1000.0))), Vec::<String>::new());
}

#[test]
fn instant_recovery_has_no_duration() {
    let mut data = flask(Some(1000.0));
    data.instant_perc = 100.0;
    let mut sums = sums();
    sums.life.inc = 10.0;
    sums.life.applies_to_other = true;
    sums.life.effect_not_removed = true;
    assert_eq!(
        texts(&sums, &data),
        [
            "Life recovered: 1,100 instantly",
            "Energy Shield recovered: 1,100 instantly"
        ],
        "an instant flask has no uptime"
    );
}

#[test]
fn a_utility_flask_shows_its_duration_effect_and_uptime() {
    let mut sums = sums();
    sums.duration_inc = 50.0;
    sums.effect_inc = 25.0;
    sums.charges_generated = 3.0;
    sums.chance_not_to_consume = 10.0;
    assert_eq!(
        texts(&sums, &flask(None)),
        [
            "Flask effect duration: 6.00s",
            "Flask effect modifier: +25%",
            "Charges generated: 3.00 per second",
            "Chance to not consume charges: 10%",
            "Flask uptime: 66% average, 60% minimum",
        ]
    );
}

#[test]
fn enough_charges_give_full_uptime() {
    let mut sums = sums();
    sums.charges_generated = 10.0;
    sums.ticks = ChargeTicks::Continuous;
    let lines = texts(&sums, &flask(None));
    assert_eq!(lines.last().map(String::as_str), Some("Flask uptime: 100%"));
}
