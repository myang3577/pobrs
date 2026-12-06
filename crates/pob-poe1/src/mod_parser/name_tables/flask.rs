//! Names for flask and tincture modifiers (`ModParser.lua:861-885`).

use crate::mod_parser::spec::NameEntry as N;

pub(in crate::mod_parser) static FLASK_NAMES: &[N] = &[
    N::new("effect", &["LocalEffect"]),
    N::new("effect of iron flasks", &["IronFlaskEffect"]),
    N::new("effect of tinctures", &["TinctureEffect"]),
    N::new("amount recovered", &["FlaskRecovery"]),
    N::new("life recovered", &["FlaskRecovery"]),
    N::new("recovery", &["FlaskLifeRecoveryLowLife"]),
    N::new("mana recovered", &["FlaskRecovery"]),
    N::new("recovery speed", &["FlaskRecoveryRate"]),
    N::new("recovery rate", &["FlaskRecoveryRate"]),
    N::new("flask recovery speed", &["FlaskRecoveryRate"]),
    N::new("flask life recovery rate", &["FlaskLifeRecoveryRate"]),
    N::new("flask mana recovery rate", &["FlaskManaRecoveryRate"]),
    N::new("extra charges", &["FlaskCharges"]),
    N::new("maximum charges", &["FlaskCharges"]),
    N::new("charges used", &["FlaskChargesUsed"]),
    N::new("charges per use", &["FlaskChargesUsed"]),
    N::new("flask charges used", &["FlaskChargesUsed"]),
    N::new("flask charges gained", &["FlaskChargesGained"]),
    N::new("charge recovery", &["FlaskChargeRecovery"]),
    N::new(
        "for flasks you use to not consume charges",
        &["FlaskChanceNotConsumeCharges"],
    ),
    N::new(
        "for tinctures to not inflict mana burn",
        &["TincturesNotInflictManaBurn"],
    ),
    N::new("mana burn rate", &["TinctureManaBurnRate"]),
];
