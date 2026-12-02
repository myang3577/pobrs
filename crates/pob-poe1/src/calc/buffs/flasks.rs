//! Active flasks (`CalcSetup` flask slots and `CalcPerform` flask buffs).

use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType, ModValue};
use pob_data_gen::game_data::GameDataBundle;

use crate::calc::gear;
use crate::calc::modlib::scale_value;
use crate::item::{ParseOptions, ParsedItem};
use crate::mod_parser::ModParser;

/// Adds the buffs and modifiers of active flasks and the `Have<Flask>` conditions.
pub(in crate::calc) fn apply(
    db: &mut ModDB<'_>,
    doc: &BuildDocument,
    data: &GameDataBundle,
    options: &ParseOptions,
    parser: &mut ModParser,
) {
    let mut any_active = false;
    let mut pending = Vec::new();
    for (raw, active) in gear::flasks(doc) {
        let parsed = ParsedItem::from_raw_item(raw, options);
        let base = parsed
            .base_name
            .as_deref()
            .and_then(|name| data.base_by_name(name));
        if let Some(name) = &parsed.base_name {
            db.state
                .set_condition(&format!("Have{}", name.replace(' ', "")), true);
        }
        if !active {
            continue;
        }
        any_active = true;
        let source = format!("Flask:{}", parsed.name);
        let (local, global) = gear::item_mods_for(&parsed, parser, &source)
            .into_iter()
            .partition::<Vec<Mod>, _>(|m| m.name == "FlaskEffect" && m.tags.is_empty());
        let item_inc: f64 = local
            .iter()
            .filter(|m| m.mod_type == ModType::Inc)
            .filter_map(|m| m.value.as_number())
            .sum();
        let buff = base
            .and_then(|def| def.flask.as_ref())
            .map_or(&[][..], |flask| flask.buff.as_slice());
        let buff_mods: Vec<Mod> = buff
            .iter()
            .flat_map(|line| parser.parse(line).with_source(&source).mods)
            .collect();
        pending.push((global, buff_mods, item_inc));
    }
    db.state.set_condition("UsingFlask", any_active);
    let player_inc = db.sum(ModType::Inc, &["FlaskEffect"], &EvalConfig::default());
    for (global, buff_mods, item_inc) in pending {
        let scale = 1.0 + (player_inc + item_inc) / 100.0;
        for m in global {
            db.add_mod(m);
        }
        for mut m in buff_mods {
            if let ModValue::Number(value) = m.value {
                m.value = ModValue::Number(scale_value(value, scale));
            }
            db.add_mod(m);
        }
    }
}
