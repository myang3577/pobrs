//! Active skill name overrides for `PoE` 1 helmet enchantments, matching `skillMap` in upstream
//! `Export/Scripts/enchant.lua`.

/// Literal substring or exact-skill overrides (`(pattern, display_name)`).
/// The three Lua-pattern entries (`Summone?d?RagingSpirit`, `AncestorTotem[^S][^l]`, `[^d]Dash`)
/// are matched separately by [`match_skill_pattern`].
pub(super) const LITERAL_SKILL_MAP: [(&str, &str); 127] = [
    ("SpiritOffering", "Spirit Offering"),
    ("Discharge", "Discharge"),
    ("AncestorTotemSlamMelee", "Ancestral Warchief"),
    ("AnimateGuardian", "Animate Guardian"),
    ("AnimateWeapon", "Animate Weapon"),
    ("BlinkArrow", "Blink Arrow"),
    ("ConversionTrap", "Conversion Trap"),
    ("MirrorArrow", "Mirror Arrow"),
    ("Spectre", "Raise Spectre"),
    ("Zombie", "Raise Zombie"),
    ("ChaosGolem", "Summon Chaos Golem"),
    ("FlameGolem", "Summon Flame Golem"),
    ("IceGolem", "Summon Ice Golem"),
    ("LightningGolem", "Summon Lightning Golem"),
    ("StoneGolem", "Summon Stone Golem"),
    ("Skeleton", "Summon Skeletons"),
    ("Bladefall", "Bladefall"),
    ("BlastRain", "Blast Rain"),
    ("ChargedAttack", "Blade Flurry"),
    ("Desecrate", "Desecrate"),
    ("DetonateDead", "Detonate Dead"),
    ("DevouringTotem", "Devouring Totem"),
    ("DominatingBlow", "Dominating Blow"),
    ("FireBeam", "Scorching Ray"),
    ("Firestorm", "Firestorm"),
    ("FreezeMine", "Freeze Mine"),
    ("EnchantmentFrenzy", "Frenzy"),
    ("GroundSlam", "Ground Slam"),
    ("HeavyStrike", "Heavy Strike"),
    ("IceSpear", "Ice Spear"),
    ("ImmortalCall", "Immortal Call"),
    ("Incinerate", "Incinerate"),
    ("KineticBlast", "Kinetic Blast"),
    ("LightningArrow", "Lightning Arrow"),
    ("ChargedDash", "Charged Dash"),
    ("PhaseRun", "Phase Run"),
    ("Puncture", "Puncture"),
    ("RejuvinationTotem", "Rejuvenation Totem"),
    ("ShockNova", "Shock Nova"),
    ("SpectralThrow", "Spectral Throw"),
    ("TectonicSlam", "Tectonic Slam"),
    ("VolatileDead", "Volatile Dead"),
    ("BoneLance", "Unearth"),
    ("CorpseEruption", "Cremation"),
    ("PowerSiphon", "Power Siphon"),
    ("Smite", "Smite"),
    ("ConsecratedPath", "Consecrated Path"),
    ("ScourgeArrow", "Scourge Arrow"),
    ("HolyRelic", "Summon Holy Relic"),
    ("HeraldOfAgony", "Herald of Agony"),
    ("HeraldOfPurity", "Herald of Purity"),
    ("Bane", "Bane"),
    ("DivineIre", "Divine Ire"),
    ("PurifyingFlame", "Purifying Flame"),
    ("Soulrend", "Soulrend"),
    ("StormBurst", "Storm Burst"),
    ("CarrionGolem", "Summon Carrion Golem"),
    ("Steelskin", "Steelskin"),
    ("Bladestorm", "Bladestorm"),
    ("Perforate", "Perforate"),
    ("Frostblink", "Frostblink"),
    ("ChainHook", "Chain Hook"),
    ("Berserk", "Berserk"),
    ("WitheringStep", "Withering Step"),
    ("SnappingAdder", "Venom Gyre"),
    ("PlagueBearer", "Plague Bearer"),
    ("SummonSkitterbots", "Summon Skitterbots"),
    ("ArtilleryBallista", "Artillery Ballista"),
    ("ArcaneCloak", "Arcane Cloak"),
    ("KineticBolt", "Kinetic Bolt"),
    ("BladeBlast", "Blade Blast"),
    ("RuneBlast", "Stormbind"),
    ("Spellslinger", "Spellslinger"),
    ("AncestralCry", "Ancestral Cry"),
    ("EnduringCry", "Enduring Cry"),
    ("SeismicCry", "Seismic Cry"),
    ("Sunder", "Sunder"),
    ("Earthshatter", "Earthshatter"),
    ("ArcanistBrand", "Arcanist Brand"),
    ("BlazingSalvo", "Blazing Salvo"),
    ("Anger", "Anger"),
    ("Clarity", "Clarity"),
    ("Determination", "Determination"),
    ("Discipline", "Discipline"),
    ("Grace", "Grace"),
    ("Haste", "Haste"),
    ("Hatred", "Hatred"),
    ("Malevolence", "Malevolence"),
    ("Precision", "Precision"),
    ("Pride", "Pride"),
    ("Vitality", "Vitality"),
    ("Wrath", "Wrath"),
    ("Zealotry", "Zealotry"),
    ("PurityOfElements", "Purity of Elements"),
    ("PurityOfFire", "Purity of Fire"),
    ("PurityOfIce", "Purity of Ice"),
    ("PurityOfLightning", "Purity of Lightning"),
    ("MortarBarrageMine", "Pyroclast Mine"),
    ("ColdProjectileMine", "Icicle Mine"),
    ("LightningExplosionMine", "Stormblast Mine"),
    ("FleshAndStone", "Flesh and Stone"),
    ("DreadBanner", "Dread Banner"),
    ("WarBanner", "War Banner"),
    ("FrostShield", "Frost Shield"),
    ("VoidSphere", "Void Sphere"),
    ("CracklingLance", "Crackling Lance"),
    ("SigilOfPower", "Sigil of Power"),
    ("Hexblast", "Hexblast"),
    ("FlameWall", "Flame Wall"),
    ("WaterSphere", "Hydrosphere"),
    ("CorruptingFever", "Corrupting Fever"),
    ("Bloodreap", "Reap"),
    ("BladeTrap", "Blade Trap"),
    ("EyeOfWinter", "Eye of Winter"),
    ("StormRain", "Storm Rain"),
    ("RageVortex", "Rage Vortex"),
    ("ShieldCrush", "Shield Crush"),
    ("SummonedReaper", "Summon Reaper"),
    ("Boneshatter", "Boneshatter"),
    ("SpectralHelix", "Spectral Helix"),
    ("DefianceBanner", "Defiance Banner"),
    ("EnergyBlade", "Energy Blade"),
    ("TornadoShot", "Tornado Shot"),
    ("Tornado", "Tornado"),
    ("VolcanicFissure", "Volcanic Fissure"),
    ("Table Charge", "Shield Charge"),
    ("Flame Dash", "Flame Dash"),
];

/// Applies the `skillMap` substring/pattern rules and final exact-name override to `skill`.
pub(super) fn resolve_skill_name(mod_id: &str, initial_skill: Option<String>) -> String {
    let mut skill = initial_skill.unwrap_or_default();
    for (pattern, name) in LITERAL_SKILL_MAP {
        if mod_id.contains(pattern) && skill.len() < pattern.len().saturating_sub(1) {
            name.clone_into(&mut skill);
        }
    }
    for (span_len, name) in [
        (match_summon_raging_spirit(mod_id), "Summon Raging Spirit"),
        (
            match_ancestor_totem_protector(mod_id),
            "Ancestral Protector",
        ),
        (match_non_charged_dash(mod_id), "Dash"),
    ] {
        if let Some(len) = span_len
            && skill.len() < len.saturating_sub(1)
        {
            name.clone_into(&mut skill);
        }
    }
    if let Some(&(_, mapped)) = LITERAL_SKILL_MAP.iter().find(|&&(key, _)| key == skill) {
        return mapped.to_owned();
    }
    skill
}

/// Matches Lua pattern `Summone?d?RagingSpirit` and returns the matched byte length.
fn match_summon_raging_spirit(text: &str) -> Option<usize> {
    for needle in [
        "SummonedRagingSpirit",
        "SummoneRagingSpirit",
        "SummondRagingSpirit",
        "SummonRagingSpirit",
    ] {
        if text.contains(needle) {
            return Some(needle.len());
        }
    }
    None
}

/// Matches Lua pattern `AncestorTotem[^S][^l]` (length 15).
fn match_ancestor_totem_protector(text: &str) -> Option<usize> {
    let prefix = "AncestorTotem";
    let mut rest = text;
    while let Some(pos) = rest.find(prefix) {
        let after = &rest.as_bytes()[pos + prefix.len()..];
        if after.len() >= 2 && after[0] != b'S' && after[1] != b'l' {
            return Some(prefix.len() + 2);
        }
        rest = &rest[pos + 1..];
    }
    None
}

/// Matches Lua pattern `[^d]Dash` (length 5).
fn match_non_charged_dash(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    for i in 1..bytes.len() {
        if bytes[i - 1] != b'd' && bytes[i..].starts_with(b"Dash") {
            return Some(5);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_lua_skill_patterns() {
        assert_eq!(
            resolve_skill_name("EnchantmentSummonedRagingSpiritDamage1", None),
            "Summon Raging Spirit"
        );
        assert_eq!(
            resolve_skill_name("EnchantmentAncestorTotemAttackSpeed1", None),
            "Ancestral Protector"
        );
        assert_eq!(
            resolve_skill_name("EnchantmentAncestorTotemSlamMeleeDamage1", None),
            "Ancestral Warchief"
        );
        assert_eq!(
            resolve_skill_name("EnchantmentChargedDashDamage1", None),
            "Charged Dash"
        );
        assert_eq!(resolve_skill_name("EnchantmentDashCooldown1", None), "Dash");
        assert_eq!(
            resolve_skill_name("EnchantmentOther", Some("Table Charge".to_owned())),
            "Shield Charge"
        );
    }
}
