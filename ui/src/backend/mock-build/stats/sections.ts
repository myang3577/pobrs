// Demo rows mirror the JSON that the Rust commands return, including null.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// A build view is a mutable type to the rule, though the IPC data is read only.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  BreakdownCellView,
  BreakdownTableView,
  BreakdownView,
  BuildView,
  CalcRowView,
  CalcSectionView,
  CellBreakdown,
  CellBreakdownPart,
  StatBreakdown,
  StatMap,
  TextSpan,
} from "../../types";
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
  readonly group: number;
  readonly rows: readonly DemoRow[];
}

const DEMO_SECTIONS: readonly DemoSection[] = [
  {
    group: 1,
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
    group: 1,
    id: "Crit",
    label: "Crits",
    rows: [
      { digits: 2, label: "Crit Chance", stat: "CritChance", unit: "%" },
      { digits: 2, label: "Crit Multiplier", stat: "CritMultiplier" },
    ],
    width: 1,
  },
  {
    group: 2,
    id: "Life",
    label: "Life",
    rows: [
      { label: "Total", stat: "Life" },
      { digits: 1, label: "Regen", stat: "LifeRegen" },
    ],
    width: 1,
  },
  {
    group: 2,
    id: "Spirit",
    label: "Spirit",
    rows: [{ label: "Total", stat: "Spirit" }],
    width: 1,
  },
  {
    group: 3,
    id: "Resist",
    label: "Resists",
    rows: [
      { label: "Fire Resist", stat: "FireResist", unit: "%" },
      { label: "Chaos Resist", stat: "ChaosResist", unit: "%" },
    ],
    width: 1,
  },
  {
    group: 3,
    id: "MiscDefences",
    label: "Other Defences",
    rows: [
      { label: "Armour", stat: "Armour" },
      { label: "Spell Block Chance", stat: "SpellBlockChance", unit: "%" },
    ],
    width: 1,
  },
  {
    group: 1,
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
  return DEMO_SECTIONS.map(({ group, id, label, rows, width }) => ({
    group,
    id,
    sub_sections: [
      {
        col_width: null,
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

function plainCell(text: string): BreakdownCellView {
  if (text === "") {
    return { spans: [] };
  }
  return { spans: [{ color: null, text }] };
}

/** Upstream's table of the gear slots of a defence (`breakdown.slot`), with one body armour. */
function demoSlots(stat: StatBreakdown): BreakdownTableView {
  return {
    columns: [
      { label: "Base", right: true },
      { label: "Inc/red", right: false },
      { label: "Total", right: true },
      { label: "Source", right: false },
      { label: "Name", right: false },
    ],
    footer: null,
    label: "Breakdown of Armour from gear",
    rows: [
      [
        plainCell(`${stat.base_total}`),
        plainCell(`x ${(1 + stat.inc_total / 100).toFixed(2)}`),
        plainCell(`${stat.final_value}`),
        plainCell("Body Armour"),
        plainCell("Demo Plate"),
      ],
    ],
  };
}

function formatDeltaPercent(value: number, positive: string, negative: string): string {
  if (value >= 0) {
    return `${value}% ${positive}`;
  }
  return `${-value}% ${negative}`;
}

function formatSignedBase(value: number): string {
  if (value < 0) {
    return `${value} base`;
  }
  return `+${value} base`;
}

function demoModValue(modType: string, value: number): string {
  if (modType === "BASE") {
    return formatSignedBase(value);
  }
  if (modType === "INC") {
    return formatDeltaPercent(value, "increased", "reduced");
  }
  if (modType === "MORE") {
    return formatDeltaPercent(value, "more", "less");
  }
  if (modType === "OVERRIDE") {
    return `Override: ${value}`;
  }
  return String(value);
}

function splitSource(source: string): readonly [string, string] {
  const colon = source.indexOf(":");
  if (colon === -1) {
    return [source, ""];
  }
  return [source.slice(0, colon), source.slice(colon + 1)];
}

function demoModTable(stat: StatBreakdown): BreakdownTableView | undefined {
  if (stat.entries.length === 0) {
    return undefined;
  }
  return {
    columns: [
      { label: "Value", right: false },
      { label: "Source", right: false },
      { label: "Source Name", right: false },
    ],
    footer: null,
    label: null,
    rows: stat.entries.map((entry) => {
      const [sourceType, sourceName] = splitSource(entry.source);
      return [
        plainCell(demoModValue(entry.mod_type, entry.value)),
        {
          spans: [{ color: null, text: sourceType }],
          tooltip: {
            kind: "lines",
            lines: [`Total from ${sourceType}:`, demoModValue(entry.mod_type, entry.value)],
          },
        },
        plainCell(sourceName),
      ];
    }),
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
  const modTable = demoModTable(stat);
  const parts: CellBreakdownPart[] = [
    { breakdown: demoLines(stat), label: null, mod_table: undefined, mods: [] },
  ];
  if (modTable !== undefined) {
    parts.push({ breakdown: undefined, label: null, mod_table: modTable, mods: stat.entries });
  }
  return { label: row.label, parts };
}

export { mockCalcSections, mockCellBreakdown };
