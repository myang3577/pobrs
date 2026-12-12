//! The helpers of `CalcBreakdown.lua` give upstream's text. Expected lines are from upstream run in
//! `LuaJIT`.

use super::{AreaBreakpoints, MultiChain, area, simple};
use crate::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType};

fn factor(text: &str, value: f64) -> (String, f64) {
    (text.to_owned(), value)
}

#[test]
fn a_chain_shows_the_factors_that_are_not_one_and_their_product() {
    let mut out = Vec::new();
    let chain = MultiChain {
        factors: vec![
            factor("1.50 ^8(a)", 1.5),
            factor("1.00 ^8(b)", 1.0),
            factor("0.50 ^8(c)", 0.5),
        ],
        ..MultiChain::new(Some(("2.00 ^8(base)".to_owned(), 2.0)))
    }
    .label("Chain:");
    assert_eq!(chain.write(&mut out), 2);
    assert_eq!(
        out,
        [
            "Chain:",
            "2.00 ^8(base)",
            "x 1.50 ^8(a)",
            "x 0.50 ^8(c)",
            "= 1.50"
        ]
    );

    let mut out = Vec::new();
    let chain = MultiChain::new(None)
        .factor("1.50 ^8(a)".to_owned(), 1.5)
        .factor("0.50 ^8(c)".to_owned(), 0.5);
    chain.write(&mut out);
    assert_eq!(out, ["x 1.50 ^8(a)", "x 0.50 ^8(c)", "= 0.75"]);
}

#[test]
fn simple_shows_the_base_and_the_modifiers() {
    let mut db = ModDB::new();
    db.add_mod(Mod::number("Life", ModType::Base, 50.0));
    db.add_mod(Mod::number("Life", ModType::Inc, 30.0));
    db.add_mod(Mod::number("Life", ModType::More, 20.0));
    let lines = simple(&db, 10.0, &EvalConfig::default(), 78.0, &["Life"]);
    assert_eq!(
        lines.unwrap_or_default(),
        [
            "(10 + 50) ^8(base)",
            "x 1.30 ^8(increased/reduced)",
            "x 1.20 ^8(more/less)",
            "= 78",
        ]
    );
}

#[test]
fn an_area_has_its_radius_and_breakpoints() {
    let points = AreaBreakpoints {
        inc: 1.0,
        more: 2.0,
        red: 3.0,
        less: 4.0,
    };
    let breakdown = area("Radius:", (18.0, 1.44, 21.6), Some(points), None);
    assert_eq!(
        breakdown.lines,
        [
            "Radius:",
            "1.8m ^8(base radius)",
            "x 1.20 ^8(square root of area of effect modifier)",
            "= 2.2m",
            "^8Next 0.1m breakpoint: 1% increased AoE / a 2% more AoE multiplier",
            "^8Previous 0.1m breakpoint: 3% reduced AoE / a 4% less AoE multiplier",
        ]
    );
    assert_eq!(breakdown.radius, Some(21.6));
}
