//! Guard buffs occupy their slots in skill order (`CalcPerform.lua`).

use pob_core::mod_db::{EvalConfig, Mod, ModDB};

use super::apply::buff_multiplier;
use super::{BuffCollector, merge_mod, scale_one};
use crate::calc::setup::Env;
use crate::calc::skill::GlobalMod;

#[derive(Default)]
pub(super) struct Guards(Vec<(String, Vec<Mod>)>);

impl Guards {
    pub(super) fn collect(&mut self, env: &Env, db: &ModDB<'_>, cfg: &EvalConfig, gm: GlobalMod) {
        let totem_allowed = gm.raw_tags.iter().any(|tag| {
            tag.fields
                .get("allowTotemBuff")
                .and_then(serde_json::Value::as_bool)
                == Some(true)
        });
        if gm.scope.not_player || (cfg.base_flags.contains("totem") && !totem_allowed) {
            return;
        }
        let mult = buff_multiplier(env, db, cfg, &gm);
        self.add(gm.effect_name, scale_one(env, gm.modifier, mult));
    }

    pub(super) fn add(&mut self, name: String, modifier: Mod) {
        if let Some((_, mods)) = self.0.iter_mut().find(|(known, _)| *known == name) {
            merge_mod(mods, modifier);
        } else {
            self.0.push((name, vec![modifier]));
        }
    }

    fn slots(mut self) -> (bool, Vec<(String, Vec<Mod>)>) {
        if let Some(index) = self
            .0
            .iter()
            .position(|(name, _)| name == "Vaal Molten Shell")
        {
            return (false, vec![self.0.swap_remove(index)]);
        }
        let mut ordinary = false;
        self.0.retain(|(name, _)| {
            if name.starts_with("Vaal") {
                true
            } else {
                !std::mem::replace(&mut ordinary, true)
            }
        });
        (ordinary, self.0)
    }

    pub(super) fn apply(self, collector: &mut BuffCollector) {
        let (ordinary, slots) = self.slots();
        if ordinary {
            collector.affected.insert("NonVaalGuardSkill".to_owned());
        }
        if !slots.is_empty() {
            collector.affected.insert("GuardSkill".to_owned());
        }
        for (name, mods) in slots {
            collector.affected.insert(name.replace(' ', ""));
            let entry = collector.by_name.entry(name).or_default();
            for modifier in mods {
                merge_mod(entry, modifier);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Guards;
    use pob_core::mod_db::Mod;

    #[test]
    fn guard_slots_keep_the_first_ordinary_guard_and_each_vaal_guard() {
        let mut guards = Guards::default();
        for name in ["Z Guard", "A Guard", "Vaal Guard", "Z Guard"] {
            guards.add(name.to_owned(), Mod::flag(name));
        }
        let (ordinary, slots) = guards.slots();
        assert!(ordinary);
        assert_eq!(
            slots
                .iter()
                .map(|(name, _)| name.as_str())
                .collect::<Vec<_>>(),
            ["Z Guard", "Vaal Guard"]
        );
    }

    #[test]
    fn vaal_molten_shell_takes_all_guard_slots() {
        let mut guards = Guards::default();
        for name in ["Z Guard", "Vaal Guard", "Vaal Molten Shell", "A Guard"] {
            guards.add(name.to_owned(), Mod::flag(name));
        }
        let (ordinary, slots) = guards.slots();
        assert!(!ordinary);
        assert_eq!(slots.len(), 1);
        assert_eq!(slots[0].0, "Vaal Molten Shell");
    }
}
