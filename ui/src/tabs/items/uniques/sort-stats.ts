// Stats that sort the unique items and the crafting affixes, in the order of upstream
// (`data.powerStatList`).

import type { FilterOption } from "./unique-filters";
import type { Game } from "../../../backend/types";

/** The label of a stat and its output name in each game. A game without the stat has no name. */
const STATS: readonly (readonly [label: string, poe1: string, poe2: string])[] = [
  ["Full DPS", "FullDPS", "FullDPS"],
  ["Combined DPS", "CombinedDPS", "CombinedDPS"],
  ["Hit DPS", "TotalDPS", "TotalDPS"],
  ["Impale + Hit DPS", "WithImpaleDPS", "WithImpaleDPS"],
  ["Average Hit", "AverageDamage", "AverageDamage"],
  ["Attack/Cast Speed", "Speed", "Speed"],
  ["DoT DPS", "TotalDot", "TotalDot"],
  ["Bleed DPS", "BleedDPS", "BleedDPS"],
  ["Ignite DPS", "IgniteDPS", "IgniteDPS"],
  ["Poison DPS", "PoisonDPS", "PoisonDPS"],
  ["Life", "Life", "Life"],
  ["Life regen", "LifeRegen", "LifeRegen"],
  ["Life leech", "LifeLeechRate", "LifeLeechRateTotal"],
  ["Armour", "Armour", "Armour"],
  ["Evasion", "Evasion", "Evasion"],
  ["Energy Shield", "EnergyShield", "EnergyShield"],
  ["Recoverable ES", "EnergyShieldRecoveryCap", "EnergyShieldRecoveryCap"],
  ["Energy Shield regen", "EnergyShieldRegen", "EnergyShieldRegen"],
  ["Energy Shield leech", "EnergyShieldLeechRate", "EnergyShieldLeechRateTotal"],
  ["Mana", "Mana", "Mana"],
  ["Mana regen", "ManaRegen", "ManaRegen"],
  ["Mana leech", "ManaLeechRate", "ManaLeechRateTotal"],
  ["Runic Ward", "", "Ward"],
  ["Spirit", "", "Spirit"],
  ["Ward", "Ward", ""],
  ["Strength", "Str", "Str"],
  ["Dexterity", "Dex", "Dex"],
  ["Intelligence", "Int", "Int"],
  ["Total Attributes", "TotalAttr", "TotalAttr"],
  ["Melee avoid chance", "MeleeAvoidChance", "MeleeAvoidChance"],
  ["Spell avoid chance", "SpellAvoidChance", "SpellAvoidChance"],
  ["Projectile avoid chance", "ProjectileAvoidChance", "ProjectileAvoidChance"],
  ["Effective Hit Pool", "TotalEHP", "TotalEHP"],
  ["Eff. Maximum Hit Taken", "SecondMinimalMaximumHitTaken", "SecondMinimalMaximumHitTaken"],
  ["Physical Max Hit", "", "PhysicalMaximumHitTaken"],
  ["Lightning Max Hit", "", "LightningMaximumHitTaken"],
  ["Cold Max Hit", "", "ColdMaximumHitTaken"],
  ["Fire Max Hit", "", "FireMaximumHitTaken"],
  ["Chaos Max Hit", "", "ChaosMaximumHitTaken"],
  ["Taken Phys dmg", "PhysicalTakenHit", "PhysicalTakenHit"],
  ["Taken Lightning dmg", "LightningTakenHit", "LightningTakenHit"],
  ["Taken Cold dmg", "ColdTakenHit", "ColdTakenHit"],
  ["Taken Fire dmg", "FireTakenHit", "FireTakenHit"],
  ["Taken Chaos dmg", "ChaosTakenHit", "ChaosTakenHit"],
  ["Crit Chance", "CritChance", "CritChance"],
  ["Crit Multiplier", "CritMultiplier", "CritMultiplier"],
  ["Bleed Chance", "BleedChance", "BleedChance"],
  ["Freeze Chance", "FreezeChance", "FreezeChance"],
  ["Ignite Chance", "IgniteChance", "IgniteChance"],
  ["Shock Chance", "ShockChance", "ShockChance"],
  ["Move speed", "EffectiveMovementSpeedMod", "EffectiveMovementSpeedMod"],
  ["Light Radius", "LightRadiusMod", "LightRadiusMod"],
  ["Block Chance", "BlockChance", "BlockChance"],
  ["Spell Block Chance", "SpellBlockChance", "SpellBlockChance"],
  ["Spell Suppression Chance", "SpellSuppressionChance", "SpellSuppressionChance"],
  ["Rarity of Items found", "", "EffectiveLootRarityMod"],
];

function statOptions(game: Game, first: string, prefix: string): readonly FilterOption<string>[] {
  const options = [{ label: first, value: "" }];
  for (const [label, poe1, poe2] of STATS) {
    const value = { poe1, poe2 }[game];
    if (value !== "") {
      options.push({ label: `${prefix}${label}`, value });
    }
  }
  return options;
}

/** The choices of the sort drop-down. The first one sorts by name. */
const SORT_OPTIONS: Readonly<Record<Game, readonly FilterOption<string>[]>> = {
  poe1: statOptions("poe1", "Sort by Name", "Sort by "),
  poe2: statOptions("poe2", "Sort by Name", "Sort by "),
};

/** The choices of the modifier sort of the affix list (`buildModSortList`). */
const MOD_SORT_OPTIONS: Readonly<Record<Game, readonly FilterOption<string>[]>> = {
  poe1: statOptions("poe1", "Default", ""),
  poe2: statOptions("poe2", "Default", ""),
};

export { MOD_SORT_OPTIONS, SORT_OPTIONS };
