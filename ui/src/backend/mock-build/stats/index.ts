// Demo rows read clearer as short literals.
/* oxlint-disable eslint/no-magic-numbers */

// A build view is a mutable type to the rule, though the IPC data is read only.

// Demo rows mirror the JSON that the Rust commands return, including null.
/* oxlint-disable eslint/no-ternary, unicorn/no-null */

import type { BuildView, StatMap } from "../../types";
import type { SidebarRow, SidebarSection, SidebarView } from "../../types/calcs";

interface DemoStat {
  readonly key: string;
  readonly label: string;
  readonly color?: string;
  readonly digits?: number;
  readonly percent?: boolean;
  /** Stat of the amount over the cap. */
  readonly overCap?: string;
  /** Shows the stat when it is zero too. */
  readonly always?: boolean;
  /** Factor from the stat to the value that shows. */
  readonly scale?: number;
  readonly lowerIsBetter?: boolean;
}

function resistance(element: string): DemoStat {
  return {
    always: true,
    color: element.toUpperCase(),
    key: `${element}Resist`,
    label: `${element} Resistance`,
    overCap: `${element}ResistOverCap`,
    percent: true,
  };
}

/** Some rows of the sidebar, in the order of upstream. */
const DEMO_SECTIONS: readonly (readonly [string, readonly DemoStat[]])[] = [
  [
    "Offence",
    [
      { digits: 1, key: "AverageDamage", label: "Average Damage" },
      { digits: 2, key: "Speed", label: "Attack Rate" },
      { digits: 2, key: "CritChance", label: "Crit Chance", percent: true },
      { key: "HitChance", label: "Hit Chance", percent: true },
      { key: "CritMultiplier", label: "Crit Multiplier", percent: true, scale: 100 },
      { digits: 1, key: "TotalDPS", label: "Hit DPS" },
      { digits: 1, key: "BleedDPS", label: "Bleed DPS" },
      { digits: 1, key: "IgniteDPS", label: "Ignite DPS" },
      { digits: 1, key: "CombinedDPS", label: "Combined DPS" },
      { color: "MANA", key: "ManaCost", label: "Mana Cost", lowerIsBetter: true },
    ],
  ],
  [
    "Attributes",
    [
      { color: "STRENGTH", key: "Str", label: "Strength" },
      { color: "DEXTERITY", key: "Dex", label: "Dexterity" },
      { color: "INTELLIGENCE", key: "Int", label: "Intelligence" },
    ],
  ],
  [
    "Survivability",
    [
      { key: "TotalEHP", label: "Effective Hit Pool" },
      { color: "PHYS", key: "PhysicalMaximumHitTaken", label: "Phys Max Hit" },
      { color: "FIRE", key: "FireMaximumHitTaken", label: "Fire Max Hit" },
      { color: "COLD", key: "ColdMaximumHitTaken", label: "Cold Max Hit" },
      { color: "LIGHTNING", key: "LightningMaximumHitTaken", label: "Lightning Max Hit" },
      { color: "CHAOS", key: "ChaosMaximumHitTaken", label: "Chaos Max Hit" },
    ],
  ],
  [
    "Pools",
    [
      { color: "SPIRIT", key: "Spirit", label: "Total Spirit" },
      { color: "SPIRIT", key: "SpiritUnreserved", label: "Unreserved Spirit" },
      { color: "LIFE", key: "Life", label: "Total Life" },
      { color: "LIFE", key: "LifeUnreserved", label: "Unreserved Life" },
      { color: "LIFE", digits: 1, key: "LifeRegen", label: "Life Regen" },
      { color: "MANA", key: "Mana", label: "Total Mana" },
      { color: "MANA", key: "ManaUnreserved", label: "Unreserved Mana" },
      { color: "ES", key: "EnergyShield", label: "Energy Shield" },
      { color: "WARD", key: "Ward", label: "Ward" },
    ],
  ],
  [
    "Defences",
    [
      { color: "EVASION", key: "Evasion", label: "Evasion rating" },
      { key: "Armour", label: "Armour" },
      {
        always: true,
        key: "PhysicalDamageReduction",
        label: "Phys. Damage Reduction",
        percent: true,
      },
      { key: "BlockChance", label: "Block Chance", percent: true },
      { key: "SpellBlockChance", label: "Spell Block Chance", percent: true },
      { color: "EVASION", key: "DeflectChance", label: "Deflect Chance", percent: true },
    ],
  ],
  [
    "Resistances",
    [resistance("Fire"), resistance("Cold"), resistance("Lightning"), resistance("Chaos")],
  ],
  ["Full DPS", [{ color: "CURRENCY", digits: 1, key: "FullDPS", label: "Full DPS" }]],
];

function demoText(value: number, stat: DemoStat): string {
  const digits = stat.digits ?? 0;
  const text = value.toLocaleString("en-US", { maximumFractionDigits: digits });
  if (stat.percent === true) {
    return `${text}%`;
  }
  return text;
}

function demoNote(stats: StatMap, stat: DemoStat): string | null {
  const over = stats[stat.overCap ?? ""];
  if (typeof over === "number" && over > 0) {
    return `+${over}%`;
  }
  return null;
}

function demoRow(stats: StatMap, stat: DemoStat, breakdowns: readonly string[]): SidebarRow[] {
  const value = stats[stat.key];
  if (typeof value !== "number" || (value === 0 && stat.always !== true)) {
    return [];
  }
  return [
    {
      breakdown: breakdowns.includes(stat.key) ? stat.key : null,
      color: stat.color ?? null,
      key: stat.key,
      label: stat.label,
      lower_is_better: stat.lowerIsBetter === true,
      negative: value < 0,
      note: demoNote(stats, stat),
      scale: stat.scale ?? 1,
      skill_part: null,
      source: null,
      text: demoText(value * (stat.scale ?? 1), stat),
    },
  ];
}

/** The sidebar of a demo build, from its stats. */
function mockSidebar(build: Omit<BuildView, "sidebar">): SidebarView {
  const player: SidebarSection[] = [];
  for (const [title, stats] of DEMO_SECTIONS) {
    const rows = stats.flatMap((stat) =>
      demoRow(build.stats, stat, build.supported_breakdown_stats),
    );
    if (build.evaluated && rows.length > 0) {
      player.push({ blocks: [rows], title });
    }
  }
  return { minion: [], player, skill_disabled: false, warnings: [] };
}

/** Adds the sidebar to a demo build. */
function withSidebar(build: Omit<BuildView, "sidebar">): BuildView {
  return { ...build, sidebar: mockSidebar(build) };
}

/** Label of a stat of the demo sidebar. */
function demoLabel(key: string): string {
  const rows = DEMO_SECTIONS.flatMap(([, stats]) => stats);
  return rows.find((row) => row.key === key)?.label ?? key;
}

export { demoLabel, withSidebar };
export { supportedBreakdownStatsForGame } from "./breakdown";
export { mockCalcSections, mockCellBreakdown } from "./sections";
export { partyLife } from "../config/party";
