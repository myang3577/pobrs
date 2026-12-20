//! Tests of the skill export with small tables in the layout of the game tables.

mod poe1;
mod poe2;
mod tables;
mod templates;

use std::path::Path;

use pob_core::Game;

use super::rules::templates_dir;
use super::{poe1 as poe1_export, poe2 as poe2_export};

#[test]
fn data_src_has_every_template_of_the_export() {
    let data_src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data-src");
    for (game, names) in [
        (Game::Poe1, &poe1_export::TEMPLATES[..]),
        (Game::Poe2, &poe2_export::TEMPLATES[..]),
    ] {
        for name in names {
            let path = templates_dir(&data_src, game).join(format!("{name}.txt"));
            assert!(path.is_file(), "{} is missing", path.display());
        }
    }
}
