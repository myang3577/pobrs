//! Pantheon powers and their modifiers (`CalcSetup.lua`, `PantheonTools.lua`).

use pob_core::build_xml::BuildMeta;
use pob_core::mod_db::{ModDB, ModStore};
use pob_data_gen::game_data::PantheonDef;

use super::Config;
use crate::mod_parser::ModParser;

/// Adds the mods of every soul of the selected major and minor pantheon gods. The name of the soul
/// of the god is the source of the mods.
pub(in crate::calc) fn add_pantheons(
    db: &mut ModDB<'_>,
    config: &Config,
    meta: &BuildMeta,
    (pantheons, parser): (&[PantheonDef], &ModParser),
) {
    for (key, fallback) in [
        ("pantheonMajorGod", &meta.pantheon_major_god),
        ("pantheonMinorGod", &meta.pantheon_minor_god),
    ] {
        let selected = config.text(key).or(fallback.as_deref()).unwrap_or("None");
        let Some(god) = pantheons.iter().find(|god| god.id == selected) else {
            continue;
        };
        let source = format!("Pantheon:{}", god.name());
        for line in god.souls.iter().flat_map(|soul| &soul.lines) {
            let result = parser.parse_line(line).with_source(&source);
            if result.is_complete() {
                for m in result.mods {
                    db.add_mod(m);
                }
            }
        }
    }
}
