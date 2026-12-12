// Demo rows mirror the JSON that the Rust commands return, including null.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// A build view is a mutable type to the rule, though the IPC data is read only.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, CalcRowView, CalcSectionView, CellBreakdown, StatMap } from "../../types";
import { mockStatBreakdown } from "./breakdown";

/** Cells of the demo sections have the stat that they show as the id. */
interface DemoRow {
  readonly label: string;
  readonly stat: string;
  readonly digits?: number;
  readonly unit?: string;
  readonly scale?: number;
}

interface DemoSection {
  readonly id: string;
  readonly label: string;
  readonly width: number;
  readonly rows: readonly DemoRow[];
}

const DEMO_SECTIONS: readonly DemoSection[] = [
  {
    id: "HitDamage",
    label: "Skill Hit Damage",
    rows: [
      { digits: 1, label: "Average Damage", stat: "AverageDamage" },
      { label: "Chance to Hit", stat: "HitChance", unit: "%" },
      { digits: 1, label: "Skill DPS", stat: "TotalDPS" },
    ],
    width: 3,
  },
  {
    id: "Crit",
    label: "Crits",
    rows: [
      { digits: 2, label: "Crit Chance", stat: "CritChance", unit: "%" },
      { digits: 2, label: "Crit Multiplier", stat: "CritMultiplier" },
    ],
    width: 1,
  },
  {
    id: "Life",
    label: "Life",
    rows: [
      { label: "Total", stat: "Life" },
      { digits: 1, label: "Regen", stat: "LifeRegen" },
    ],
    width: 1,
  },
  { id: "Spirit", label: "Spirit", rows: [{ label: "Total", stat: "Spirit" }], width: 1 },
  {
    id: "Resist",
    label: "Resists",
    rows: [
      { label: "Fire Resist", stat: "FireResist", unit: "%" },
      { label: "Chaos Resist", stat: "ChaosResist", unit: "%" },
    ],
    width: 1,
  },
  {
    id: "MiscDefences",
    label: "Other Defences",
    rows: [
      { label: "Armour", stat: "Armour" },
      { label: "Spell Block Chance", stat: "SpellBlockChance", unit: "%" },
    ],
    width: 1,
  },
  {
    id: "DamageTaken",
    label: "Damage Taken",
    rows: [
      { label: "Effective Hit Pool", stat: "TotalEHP" },
      { label: "Physical Max Hit", stat: "PhysicalMaximumHitTaken" },
    ],
    width: 3,
  },
];

function demoRows(build: BuildView, stats: StatMap, row: DemoRow): CalcRowView[] {
  const value = stats[row.stat];
  if (typeof value !== "number" || value === 0) {
    return [];
  }
  const text = value.toLocaleString("en-US", { maximumFractionDigits: row.digits ?? 0 });
  let id: string | null = null;
  if (build.supported_breakdown_stats.includes(row.stat)) {
    id = row.stat;
  }
  const cell = { id, text: [{ color: null, text: `${text}${row.unit ?? ""}` }] };
  return [{ cells: [cell], color: null, label: row.label }];
}

/** The sections of the Calcs tab for a demo build with `stats`. */
function mockCalcSections(build: BuildView, stats: StatMap): readonly CalcSectionView[] {
  return DEMO_SECTIONS.map(({ id, label, rows, width }) => ({
    id,
    sub_sections: [
      {
        collapsed: false,
        extra: [],
        id: label.replaceAll(/[^A-Za-z0-9]/gu, ""),
        label,
        rows: rows.flatMap((row) => demoRows(build, stats, row)),
      },
    ],
    width,
  })).filter(({ sub_sections: [sub] }) => sub !== undefined && sub.rows.length > 0);
}

/** The breakdown of a cell of `mockCalcSections`. */
function mockCellBreakdown(build: BuildView, cell: string): CellBreakdown | undefined {
  const stat = mockStatBreakdown(build, cell);
  const row = DEMO_SECTIONS.flatMap(({ rows }) => rows).find((entry) => entry.stat === cell);
  if (stat === undefined || row === undefined) {
    return undefined;
  }
  return { label: row.label, parts: [{ label: null, mods: [], stat }] };
}

export { mockCalcSections, mockCellBreakdown };
