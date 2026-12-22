//! Calculations of the Calcs tab: the modes, and the modifiers of its cells.

mod hands;
mod modes;

use pob_core::CalcRequest;
use pob_core::mod_db::{ModQuery, ModType};
use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::calc::{CalcResponse, Poe1GameData, calculate_request};

use crate::{Node, Spec, build_xml, constants, data, tree};

/// A query for the modifiers `name` in the skill context `cfg`.
fn query(name: &str, kind: ModType, cfg: &str) -> ModQuery {
    ModQuery {
        names: vec![name.to_owned()],
        is_list: false,
        mod_type: Some(kind),
        cfg: Some(cfg.to_owned()),
        enemy: false,
        actor: None,
        source: None,
    }
}

fn calculate(
    spec: &Spec<'_>,
    nodes: &[Node],
    request: &CalcRequest<'_>,
) -> Result<CalcResponse, Box<dyn std::error::Error>> {
    calculate_with(&data()?, spec, nodes, request)
}

fn calculate_with(
    data: &GameDataBundle,
    spec: &Spec<'_>,
    nodes: &[Node],
    request: &CalcRequest<'_>,
) -> Result<CalcResponse, Box<dyn std::error::Error>> {
    let game = Poe1GameData {
        tree: &tree(nodes)?,
        data: &serde_json::from_value(serde_json::to_value(data)?)?,
        constants: &constants()?,
        parser: crate::parser(),
    };
    Ok(calculate_request(&build_xml(spec)?, &game, request)?)
}
