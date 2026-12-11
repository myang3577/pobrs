//! Ailments and buildup.

use pob_core::mod_db::{KeywordFlags, ModFlags};

use crate::mod_parser::scope::names;

phrases! {
    /// Ailments and buildup.
    pub(in crate::mod_parser) static AILMENTS |c| {
        "to shock" => names(&["EnemyShockChance"]),
        "shock chance" => names(&["EnemyShockChance"]),
        "chance to shock" => names(&["EnemyShockChance"]),
        "to freeze" => names(&["EnemyFreezeChance"]),
        "freeze chance" => names(&["EnemyFreezeChance"]),
        "chance to freeze" => names(&["EnemyFreezeChance"]),
        "to ignite" => names(&["EnemyIgniteChance"]),
        "ignite chance" => names(&["EnemyIgniteChance"]),
        "chance to ignite" => names(&["EnemyIgniteChance"]),
        "to freeze, shock and ignite" =>
            names(&["EnemyFreezeChance", "EnemyShockChance", "EnemyIgniteChance"]),
        "flammability magnitude" => names(&["EnemyIgniteChance"]),
        "magnitude of shock" => names(&["EnemyShockMagnitude"]),
        "magnitude of shock you inflict" => names(&["EnemyShockMagnitude"]),
        "magnitude of chill" => names(&["EnemyChillMagnitude"]),
        "magnitude of chill you inflict" => names(&["EnemyChillMagnitude"]),
        "magnitude of jagged ground you create" => names(&["EnemyJaggedGroundMagnitude"]),
        "magnitude of bleeding" => names(&["AilmentMagnitude"]).keywords(KeywordFlags::BLEED),
        "magnitude of bleeding you inflict" =>
            names(&["AilmentMagnitude"]).keywords(KeywordFlags::BLEED),
        "magnitude of ignite" => names(&["AilmentMagnitude"]).keywords(KeywordFlags::IGNITE),
        "magnitude of ignite [you inflict]" =>
            names(&["AilmentMagnitude"]).keywords(KeywordFlags::IGNITE),
        "ignite magnitude" => names(&["AilmentMagnitude"]).keywords(KeywordFlags::IGNITE),
        "bleed magnitude" => names(&["AilmentMagnitude"]).keywords(KeywordFlags::BLEED),
        "magnitude of poison" => names(&["AilmentMagnitude"]).keywords(KeywordFlags::POISON),
        "magnitude of poisons" => names(&["AilmentMagnitude"]).keywords(KeywordFlags::POISON),
        "magnitude of poison you inflict" =>
            names(&["AilmentMagnitude"]).keywords(KeywordFlags::POISON),
        "magnitude of poisons you inflict" =>
            names(&["AilmentMagnitude"]).keywords(KeywordFlags::POISON),
        "effect of poison you inflict" => names(&["AilmentEffect"]).keywords(KeywordFlags::POISON),
        "effect of poisons you inflict" => names(&["AilmentEffect"]).keywords(KeywordFlags::POISON),
        "magnitude of ailments" => names(&["AilmentMagnitude"]),
        "magnitude of ailments you inflict" => names(&["AilmentMagnitude"]),
        "magnitude of damaging ailments" => names(&["AilmentMagnitude"])
            .keywords(KeywordFlags::POISON | KeywordFlags::BLEED | KeywordFlags::IGNITE),
        "magnitude of damaging ailments you inflict" => names(&["AilmentMagnitude"])
            .keywords(KeywordFlags::POISON | KeywordFlags::BLEED | KeywordFlags::IGNITE),
        "effect of lightning ailments" => names(&["EnemyShockMagnitude"]),
        "effect of chill and shock on you" => names(&["SelfChillEffect", "SelfShockEffect"]),
        "chill effect" => names(&["EnemyChillMagnitude"]),
        "effect of cold ailments" => names(&["EnemyChillMagnitude"]),
        "effect of chill on you" => names(&["SelfChillEffect"]),
        "effect of freeze on you" => names(&["SelfFreezeEffect"]),
        "effect of shock on you" => names(&["SelfShockEffect"]),
        "effect of non-damaging ailments on you" =>
            names(&["SelfChillEffect", "SelfFreezeEffect", "SelfShockEffect"]),
        "effect of non-damaging ailments" =>
            names(&["EnemyShockMagnitude", "EnemyChillMagnitude", "EnemyFreezeBuildup"]),
        "effect of non-damaging ailments you inflict" =>
            names(&["EnemyShockMagnitude", "EnemyChillMagnitude", "EnemyFreezeBuildup"]),
        "magnitude of non-damaging ailments you inflict" =>
            names(&["EnemyShockMagnitude", "EnemyChillMagnitude", "EnemyFreezeBuildup"]),
        "shock duration" => names(&["EnemyShockDuration"]),
        "duration of shocks you inflict" => names(&["EnemyShockDuration"]),
        "shock duration on you" => names(&["SelfShockDuration"]),
        "duration of lightning ailments" => names(&["EnemyShockDuration", "EnemySapDuration"]),
        "freeze duration" => names(&["EnemyFreezeDuration"]),
        "duration of freezes you inflict" => names(&["EnemyFreezeDuration"]),
        "freeze duration on you" => names(&["SelfFreezeDuration"]),
        "freeze threshold" => names(&["FreezeThreshold"]),
        "chill duration" => names(&["EnemyChillDuration"]),
        "duration of chills you inflict" => names(&["EnemyChillDuration"]),
        "chill duration on you" => names(&["SelfChillDuration"]),
        "duration of cold ailments" =>
            names(&["EnemyFreezeDuration", "EnemyChillDuration", "EnemyBrittleDuration"]),
        "chill and freeze duration" => names(&["EnemyFreezeDuration", "EnemyChillDuration"]),
        "ignite duration" => names(&["EnemyIgniteDuration"]),
        "duration of ignites you inflict" => names(&["EnemyIgniteDuration"]),
        "ignite duration on you" => names(&["SelfIgniteDuration"]),
        "duration of ignite on you" => names(&["SelfIgniteDuration"]),
        "effect of ignite on you" => names(&["SelfIgniteEffect"]),
        "magnitude of ignite on you" => names(&["SelfIgniteEffect"]),
        "duration of elemental ailments" => names(&["EnemyElementalAilmentDuration"]),
        "duration of elemental ailments on you" => names(&["SelfElementalAilmentDuration"]),
        "duration of elemental status ailments" => names(&["EnemyElementalAilmentDuration"]),
        "duration of ailments" => names(&["EnemyAilmentDuration"]),
        "duration of ailments on you" => names(&["SelfAilmentDuration"]),
        "elemental ailment duration on you" => names(&["SelfElementalAilmentDuration"]),
        "duration of ailments you inflict" => names(&["EnemyAilmentDuration"]),
        "duration of ailments inflicted" => names(&["EnemyAilmentDuration"]),
        "duration of ailments inflicted on you" => names(&["SelfAilmentDuration"]),
        "duration of damaging ailments" =>
            names(&["EnemyIgniteDuration", "EnemyBleedDuration", "EnemyPoisonDuration"]),
        "duration of damaging ailments on you" =>
            names(&["SelfIgniteDuration", "SelfBleedDuration", "SelfPoisonDuration"]),
        "duration of ignite, shock and chill" =>
            names(&["EnemyShockDuration", "EnemyChillDuration", "EnemyIgniteDuration"]),
        "chance to inflict ailments" => names(&["AilmentChance"]),
        "chance to inflict elemental ailments" => names(&["EnemyIgniteChance", "EnemyShockChance"]),
        "to poison" => names(&["PoisonChance"]),
        "to cause poison" => names(&["PoisonChance"]),
        "to poison on hit" => names(&["PoisonChance"]),
        "poison duration" => names(&["EnemyPoisonDuration"]),
        "poison duration on you" => names(&["SelfPoisonDuration"]),
        "duration of poisons on you" => names(&["SelfPoisonDuration"]),
        "duration of poisons you inflict" => names(&["EnemyPoisonDuration"]),
        "to cause bleeding" => names(&["BleedChance"]),
        "to cause bleeding on hit" => names(&["BleedChance"]),
        "to inflict bleeding" => names(&["BleedChance"]),
        "to inflict bleeding on hit" => names(&["BleedChance"]),
        "to bleed" => names(&["BleedChance"]),
        "bleed duration" => names(&["EnemyBleedDuration"]),
        "bleeding duration" => names(&["EnemyBleedDuration"]),
        "bleed duration on you" => names(&["SelfBleedDuration"]),
        "bleeding duration on you" => names(&["SelfBleedDuration"]),
        "duration of bleeding on you" => names(&["SelfBleedDuration"]),
        "magnitude of bleeding on you" => names(&["SelfBleedEffect"]),
        "to blind enemies on hit" => names(&["BlindChance"]),
        "curse magnitudes" => names(&["CurseEffect"]),
        "aura magnitudes" => names(&["AuraEffect"]),
        "to daze" => names(&["DazeChance"]),
        "to inflict daze" => names(&["DazeChance"]),
        "electrocute buildup" => names(&["EnemyElectrocuteBuildup"]),
        "stun buildup" => names(&["EnemyHeavyStunBuildup"]),
        "projectile stun buildup" => names(&["EnemyHeavyStunBuildup"]).flags(ModFlags::PROJECTILE),
        "freeze buildup" => names(&["EnemyFreezeBuildup"]),
        "pin buildup" => names(&["EnemyPinBuildup"]),
        "immobilisation buildup" => names(&["EnemyImmobilisationBuildup"]),
    }
}
