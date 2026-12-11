//! Chances to evade.

use super::eval_mods;

#[test]
fn a_fixed_chance_to_evade_is_not_one_chance_for_all_attacks() -> Result<(), String> {
    let single = |mods: &[&str]| Ok::<_, String>(eval_mods(mods)?.flag("noSplitEvade"));
    assert_eq!(single(&[])?, Some(true));
    assert_eq!(single(&["Cannot Evade Enemy Attacks"])?, None);
    Ok(())
}
