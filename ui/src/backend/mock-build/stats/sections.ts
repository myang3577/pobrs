// Demo rows mirror the JSON that the Rust commands return, including null.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// A build view is a mutable type to the rule, though the IPC data is read only.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  BreakdownView,
  BuildView,
  CalcRowView,
  CalcSectionView,
  CellBreakdown,
  StatBreakdown,
  StatMap,
  TextSpan,
} from "../../types";
import type { BreakdownTableView } from "../../types/calcs";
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

function demoLine(text: string, note: string): readonly TextSpan[] {
  return [
    { color: null, text },
    { color: "DISABLED", text: note },
  ];
}

function plainCell(text: string): readonly TextSpan[] {
  return [{ color: null, text }];
}

/** Upstream's table of the gear slots of a defence (`breakdown.slot`), with one body armour. */
function demoSlots(stat: StatBreakdown): BreakdownTableView {
  return {
    columns: ["Base", "Inc/red", "More/less", "Total", "Source", "Name"],
    footer: null,
    label: "Breakdown of Armour from gear",
    rows: [
      [
        plainCell(`${stat.base_total}`),
        plainCell(`x ${(1 + stat.inc_total / 100).toFixed(2)}`),
        plainCell(""),
        plainCell(`${stat.final_value}`),
        plainCell("Body Armour"),
        plainCell("Demo Plate"),
      ],
    ],
  };
}

/** Upstream's lines for a value from its base and its increased and more modifiers. */
function demoLines(stat: StatBreakdown): BreakdownView {
  const lines = [demoLine(`${stat.base_total} `, "(base)")];
  if (stat.inc_total !== 0) {
    lines.push(demoLine(`x ${(1 + stat.inc_total / 100).toFixed(2)} `, "(increased/reduced)"));
  }
  if (stat.more_mult !== 1) {
    lines.push(demoLine(`x ${stat.more_mult.toFixed(2)} `, "(more/less)"));
  }
  lines.push([{ color: null, text: `= ${stat.final_value}` }]);
  const tables: BreakdownTableView[] = [];
  if (stat.stat_key === "Armour") {
    tables.push(demoSlots(stat));
  }
  return { lines, radius: null, tables };
}

/** The breakdown of a cell of `mockCalcSections`. */
function mockCellBreakdown(build: BuildView, cell: string): CellBreakdown | undefined {
  const stat = mockStatBreakdown(build, cell);
  const row = DEMO_SECTIONS.flatMap(({ rows }) => rows).find((entry) => entry.stat === cell);
  if (stat === undefined || row === undefined) {
    return undefined;
  }
  return {
    label: row.label,
    parts: [
      { breakdown: demoLines(stat), label: null, mods: [] },
      { breakdown: undefined, label: "Modifiers", mods: stat.entries },
    ].filter((part) => part.breakdown !== undefined || part.mods.length > 0),
  };
}

export { mockCalcSections, mockCellBreakdown };
