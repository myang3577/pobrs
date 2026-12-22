//! The `PoE` 1 cluster jewel tables of the committed game data, for test bundles.

use std::sync::OnceLock;

use serde::Deserialize;
use serde_json::{Map, Value};

use crate::shipped::workspace_data_dir;

/// The cluster jewel tables of `data/game-data-poe1.json`.
#[derive(Deserialize)]
struct ClusterTables {
    cluster_jewels: Vec<Value>,
    cluster_special_skills: Value,
}

fn tables() -> &'static ClusterTables {
    static TABLES: OnceLock<ClusterTables> = OnceLock::new();
    TABLES.get_or_init(|| {
        let path = workspace_data_dir().join("game-data-poe1.json");
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|err| unreachable!("{} is readable: {err}", path.display()));
        serde_json::from_str(&text)
            .unwrap_or_else(|err| unreachable!("{} has cluster tables: {err}", path.display()))
    })
}

/// The committed `cluster_jewels` and `cluster_special_skills` tables of `PoE` 1.
#[must_use]
pub fn poe1_cluster_tables() -> (Value, Value) {
    let tables = tables();
    (
        Value::Array(tables.cluster_jewels.clone()),
        tables.cluster_special_skills.clone(),
    )
}

/// The cluster jewel JSON `jewel` with the ring layout of its `size` from the committed data.
#[must_use]
pub fn cluster_jewel(jewel: Value) -> Value {
    let Value::Object(mut fields) = jewel else {
        return jewel;
    };
    let shipped = tables()
        .cluster_jewels
        .iter()
        .find(|shipped| shipped["size"] == fields["size"]);
    let layout = [
        "size_index",
        "small_indices",
        "notable_indices",
        "socket_indices",
        "total_indices",
    ];
    for key in layout {
        if let Some(value) = shipped.and_then(|shipped| shipped.get(key)) {
            fields.entry(key).or_insert_with(|| value.clone());
        }
    }
    Value::Object(Map::from_iter(fields))
}
