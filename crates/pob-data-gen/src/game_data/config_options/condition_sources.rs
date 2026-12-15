//! Sources that already grant the conditions of a configuration checkbox.

use std::collections::BTreeMap;

use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType};

use super::{ConfigEffect, ConfigOptionKind, ConfigSection};

/// Returns the sources of options whose conditions are all supplied outside the option.
#[must_use]
pub fn config_condition_sources(
    sections: &[ConfigSection],
    player: &ModDB<'_>,
    enemy: &ModDB<'_>,
) -> BTreeMap<String, Vec<String>> {
    sections
        .iter()
        .flat_map(|section| &section.options)
        .filter(|option| option.kind == ConfigOptionKind::Check)
        .filter_map(|option| {
            let sources = sources_for(&option.effects, player, enemy);
            (!sources.is_empty()).then(|| (option.id.clone(), sources))
        })
        .collect()
}

fn sources_for(effects: &[ConfigEffect], player: &ModDB<'_>, enemy: &ModDB<'_>) -> Vec<String> {
    let cfg = EvalConfig::default();
    let mut names: Vec<String> = Vec::new();
    for effect in effects.iter().filter(|effect| {
        effect.modifier.mod_type == "FLAG" && effect.modifier.name.starts_with("Condition:")
    }) {
        let db = if effect.enemy { enemy } else { player };
        let sources: Vec<_> = db
            .tabulate(Some(ModType::Flag), &[&effect.modifier.name], &cfg)
            .into_iter()
            .filter_map(|row| row.source_mod.source)
            .filter(|source| source != "Base" && source != &effect.source)
            .collect();
        if sources.is_empty() {
            return Vec::new();
        }
        for source in &sources {
            let name = source_name(source);
            if !names.iter().any(|seen| seen == name) {
                names.push(name.to_owned());
            }
        }
    }
    names
}

fn source_name(source: &str) -> &str {
    if source == "Custom" || source.starts_with("Custom:") {
        return "Custom modifiers";
    }
    source
        .strip_prefix("Tree:")
        .or_else(|| source.strip_prefix("Item:"))
        .unwrap_or(source)
}
