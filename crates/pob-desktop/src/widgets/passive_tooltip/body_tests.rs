use rubigo::Theme;

use super::{ONLY_WEAPON_SET_WARNING, WeaponSetWarning, render_only_weapon_set_warning};

#[test]
fn only_weapon_set_warning_renders_only_when_enabled() {
    let theme = Theme::hairline();
    assert!(render_only_weapon_set_warning(WeaponSetWarning::None, &theme).is_none());
    assert!(render_only_weapon_set_warning(WeaponSetWarning::OutsideWeaponSet, &theme).is_some());
    assert!(ONLY_WEAPON_SET_WARNING.contains("weapon set allocation mode"));
}
