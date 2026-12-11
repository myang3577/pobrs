//! Damage gained as or converted to a random element (`CalcOffence.lua:1483-1547`).

use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModType, ModValue};

/// Modifiers that name a random element: the name, the prefix of the names of the modifiers that
/// replace it, and the elements.
const RANDOM: [(&str, &str, &[&str]); 4] = [
    (
        "DamageGainAsRandom",
        "DamageGainAs",
        &["Fire", "Cold", "Lightning"],
    ),
    (
        "PhysicalDamageGainAsRandom",
        "PhysicalDamageGainAs",
        &["Fire", "Cold", "Lightning"],
    ),
    (
        "PhysicalDamageConvertToRandom",
        "PhysicalDamageConvertTo",
        &["Fire", "Cold", "Lightning"],
    ),
    (
        "PhysicalDamageGainAsColdOrLightning",
        "PhysicalDamageGainAs",
        &["Cold", "Lightning"],
    ),
];

/// Modifiers that replace the modifiers with a random element. The `physMode` config value selects
/// the element, and `AVERAGE` splits a modifier over its elements.
pub(super) fn random_element_mods(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    phys_mode: &str,
) -> Vec<Mod> {
    let mut mods = Vec::new();
    for (name, prefix, elements) in RANDOM {
        // A modifier without fire splits for the fire mode as well.
        let splits = phys_mode == "AVERAGE" || phys_mode == "FIRE" && elements[0] != "Fire";
        let share = if splits {
            u32::try_from(elements.len()).map_or(1.0, |count| 1.0 / f64::from(count))
        } else {
            1.0
        };
        for entry in db.tabulate(Some(ModType::Base), &[name], cfg) {
            let Some(value) = entry.source_mod.value.as_number() else {
                continue;
            };
            let chosen = elements
                .iter()
                .filter(|element| splits || element.eq_ignore_ascii_case(phys_mode));
            for element in chosen {
                let mut modifier = entry.source_mod.clone();
                modifier.name = format!("{prefix}{element}");
                modifier.value = ModValue::Number(value * share);
                mods.push(modifier);
            }
        }
    }
    mods
}

#[cfg(test)]
mod tests {
    use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType};

    use super::random_element_mods;

    fn shares(name: &str, phys_mode: &str) -> Vec<(String, f64)> {
        let mut db = ModDB::new();
        db.add_mod(Mod::number(name, ModType::Base, 60.0));
        random_element_mods(&db, &EvalConfig::default(), phys_mode)
            .into_iter()
            .map(|m| (m.name, m.value.as_number().unwrap_or_default()))
            .collect()
    }

    #[test]
    fn a_random_element_is_split_or_chosen() {
        let named = |list: &[(&str, f64)]| -> Vec<(String, f64)> {
            list.iter().map(|(n, v)| ((*n).to_owned(), *v)).collect()
        };
        assert_eq!(
            shares("PhysicalDamageConvertToRandom", "AVERAGE"),
            named(&[
                ("PhysicalDamageConvertToFire", 20.0),
                ("PhysicalDamageConvertToCold", 20.0),
                ("PhysicalDamageConvertToLightning", 20.0),
            ])
        );
        assert_eq!(
            shares("DamageGainAsRandom", "COLD"),
            named(&[("DamageGainAsCold", 60.0)])
        );
        assert_eq!(
            shares("PhysicalDamageGainAsColdOrLightning", "FIRE"),
            named(&[
                ("PhysicalDamageGainAsCold", 30.0),
                ("PhysicalDamageGainAsLightning", 30.0),
            ])
        );
    }
}
