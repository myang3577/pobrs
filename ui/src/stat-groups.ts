// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { Game, StatMap } from "./backend/types";

type StatFormat = "dec1" | "dec2" | "int" | "percent" | "ratio";

interface StatRow {
  readonly key: string;
  readonly label: string;
  readonly format: StatFormat;
  /** Stat key of an overcap value shown next to this row. */
  readonly overcapKey?: string;
  /** Show only for this game. */
  readonly game?: Game;
}

interface StatGroup {
  readonly title: string;
  readonly rows: readonly StatRow[];
}

function row(key: string, label: string, format: StatFormat): StatRow {
  return { format, key, label };
}

function resist(name: string): StatRow {
  return {
    format: "percent",
    key: `${name}Resist`,
    label: `${name} Resistance`,
    overcapKey: `${name}ResistOverCap`,
  };
}

/** Sidebar sections, in the order of the upstream PoB sidebar. */
const STAT_GROUPS: readonly StatGroup[] = [
  {
    rows: [
      row("TotalDPS", "Total DPS", "dec1"),
      row("AverageDamage", "Average Damage", "dec1"),
      row("Speed", "Speed", "dec2"),
      row("CritChance", "Crit Chance", "percent"),
      row("CritMultiplier", "Crit Multiplier", "ratio"),
      row("HitChance", "Hit Chance", "percent"),
      row("AccuracyHitChance", "Accuracy Hit Chance", "percent"),
    ],
    title: "Offence",
  },
  {
    rows: [
      row("Life", "Life", "int"),
      row("Mana", "Mana", "int"),
      row("EnergyShield", "Energy Shield", "int"),
      { ...row("Spirit", "Spirit", "int"), game: "poe2" },
    ],
    title: "Pools",
  },
  {
    rows: [
      row("Str", "Strength", "int"),
      row("Dex", "Dexterity", "int"),
      row("Int", "Intelligence", "int"),
    ],
    title: "Attributes",
  },
  {
    rows: [
      row("Armour", "Armour", "int"),
      row("Evasion", "Evasion", "int"),
      row("PhysicalDamageReduction", "Physical Damage Reduction", "percent"),
      row("MeleeEvadeChance", "Melee Evade Chance", "percent"),
      row("BlockChance", "Block Chance", "percent"),
      row("SpellBlockChance", "Spell Block Chance", "percent"),
      row("SpellSuppressionChance", "Spell Suppression Chance", "percent"),
      row("TotalEHP", "Total EHP", "int"),
    ],
    title: "Defences",
  },
  {
    rows: [resist("Fire"), resist("Cold"), resist("Lightning"), resist("Chaos")],
    title: "Resistances",
  },
  {
    rows: [
      row("LifeRegen", "Life Regeneration", "dec1"),
      row("ManaRegen", "Mana Regeneration", "dec1"),
      row("EnergyShieldRecharge", "Energy Shield Recharge", "dec1"),
      row("MovementSpeedMod", "Movement Speed", "ratio"),
    ],
    title: "Recovery & Movement",
  },
];

const MISSING = "—";
const LOCALE = "en-US";

function fixed(value: number, digits: number): string {
  return value.toLocaleString(LOCALE, {
    maximumFractionDigits: digits,
    minimumFractionDigits: digits,
  });
}

/** A `ratio` is a multiplier that the sidebar shows as a percentage. */
const FORMATTERS: Readonly<Record<StatFormat, (value: number) => string>> = {
  dec1: (value) => fixed(value, 1),
  dec2: (value) => fixed(value, 2),
  int: (value) => Math.round(value).toLocaleString(LOCALE),
  percent: (value) => `${value.toLocaleString(LOCALE, { maximumFractionDigits: 2 })}%`,
  ratio: (value) => `${Math.round(value * 100).toLocaleString(LOCALE)}%`,
};

/** Formats a stat. A missing or non-finite value shows as a dash. */
function formatStat(value: number | null | undefined, format: StatFormat): string {
  if (typeof value !== "number" || !Number.isFinite(value)) {
    return MISSING;
  }
  return FORMATTERS[format](value);
}

/** Rows of a group that the build has a value for, and that apply to the game. */
function visibleRows(group: StatGroup, game: Game, stats: StatMap): readonly StatRow[] {
  return group.rows.filter(
    (candidate) => (candidate.game ?? game) === game && typeof stats[candidate.key] === "number",
  );
}

export { formatStat, STAT_GROUPS, visibleRows };
export type { StatRow };
