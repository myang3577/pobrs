//! Increased and more modifiers in calculation breakdowns.

use pob_core::breakdown::Breakdowns;
use pob_core::breakdown::lua_format::{f, ne};
use pob_core::mod_db::{EvalConfig, ModStore, ModType};

/// `breakdown.mod`: increased and more modifiers of `names`, when they change the value.
#[must_use]
pub(in crate::calc) fn mod_lines(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    names: &[&str],
) -> Option<Vec<String>> {
    let inc = db.sum(ModType::Inc, names, cfg);
    let more = db.more(names, cfg);
    (inc != 0.0 || ne(more, 1.0)).then(|| {
        vec![
            format!("{} ^8(increased/reduced)", f(1.0 + inc / 100.0, 2)),
            format!("x {} ^8(more/less)", f(more, 2)),
            format!("= {}", f((1.0 + inc / 100.0) * more, 2)),
        ]
    })
}

/// `breakdown[name] = breakdown.mod(...)`, which removes the breakdown when the modifiers do not
/// change the value.
pub(in crate::calc) fn set_mod(
    b: &mut Breakdowns,
    name: &str,
    (db, cfg): (&dyn ModStore, &EvalConfig),
    names: &[&str],
) {
    match mod_lines(db, cfg, names) {
        Some(lines) => b.set(name, lines),
        None => b.remove(name),
    }
}
