//! The `PoE 1` jewel radius rings of the timeless jewels. Upstream `PassiveTreeView.lua` loads
//! `TreeData/PassiveSkillScreen<Conqueror>JewelCircle{1,2}.png` and draws them around a socketed
//! timeless jewel instead of the shaded rings.

use std::collections::BTreeMap;
use std::path::Path;

use crate::assets::export::copy_file;

/// The conquerors whose ring art upstream loads.
const CONQUERORS: &[&str] = &[
    "EternalEmpire",
    "Kalguuran",
    "Karui",
    "Maraketh",
    "Templar",
    "Vaal",
];

/// Copies the ring art of each conqueror into `<out_dir>/ui/tree/` and adds it to `ui_icons` by
/// file stem. A missing file is an error.
pub(crate) fn export_conqueror_rings(
    pob_src: &Path,
    out_dir: &Path,
    ui_icons: &mut BTreeMap<String, String>,
) -> Result<(), String> {
    let tree_root = pob_src.join("TreeData");
    for conqueror in CONQUERORS {
        for ring in 1..=2 {
            let stem = format!("PassiveSkillScreen{conqueror}JewelCircle{ring}");
            let file_name = format!("{stem}.png");
            let src = tree_root.join(&file_name);
            if !src.is_file() {
                return Err(format!("missing PoE 1 conqueror ring {}", src.display()));
            }
            let rel_path = format!("ui/tree/{file_name}");
            copy_file(&src, &out_dir.join(&rel_path))?;
            ui_icons.insert(stem, rel_path);
        }
    }
    Ok(())
}
