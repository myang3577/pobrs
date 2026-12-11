// Display text of structural build diff entries.

// Zero, one, and percentages read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type {
  BuildDiff,
  DiffKind,
  GemDiff,
  ItemDiffSummary,
  SkillGroupDiff,
  TreeSpecDiff,
} from "../../../backend/types";
import { statLabel } from "../../../stats/stat-label";

const LOCALE = "en-US";
const MISSING = "—";

const KIND_LABELS: Readonly<Record<DiffKind, string>> = {
  added: "Added",
  changed: "Changed",
  removed: "Removed",
};

function signOf(value: number): string {
  if (value < 0) {
    return "-";
  }
  return "+";
}

function numberText(value: number): string {
  return value.toLocaleString(LOCALE, { maximumFractionDigits: 2 });
}

function signedText(value: number): string {
  return `${signOf(value)}${numberText(Math.abs(value))}`;
}

/** The relative change as a signed percentage. A dash when the base is not positive. */
function relativeText(relative: number | null): string {
  if (relative === null) {
    return MISSING;
  }
  const percent = Math.abs(relative * 100).toLocaleString(LOCALE, { maximumFractionDigits: 1 });
  return `${signOf(relative)}${percent}%`;
}

function optionalText(value: string | number | null): string {
  if (value === null) {
    return MISSING;
  }
  return String(value);
}

function flagText(value: boolean | null): string {
  if (value === null) {
    return MISSING;
  }
  if (value) {
    return "Yes";
  }
  return "No";
}

function itemMarkers(
  summary: ItemDiffSummary,
  active: boolean | null,
  showModified: boolean,
): readonly string[] {
  const markers: string[] = [];
  if (showModified && summary.raw_text_changed) {
    markers.push("modified");
  }
  if (active === false) {
    markers.push("inactive");
  }
  return markers;
}

/** Item name, or its base, with markers for changed item text or an inactive slot. */
function itemText(
  summary: ItemDiffSummary | null,
  active: boolean | null,
  showModified: boolean,
): string {
  if (summary === null) {
    return MISSING;
  }
  const title = summary.name ?? summary.base_name ?? `Item ${summary.item_id}`;
  const markers = itemMarkers(summary, active, showModified);
  if (markers.length === 0) {
    return title;
  }
  return `${title} (${markers.join(", ")})`;
}

/** A table of diff rows. `kind` colors a row. */
interface DiffTableData {
  readonly emptyMessage: string;
  readonly label: string;
  readonly headers: readonly string[];
  readonly rows: readonly {
    readonly key: string;
    readonly kind: DiffKind | undefined;
    readonly cells: readonly string[];
  }[];
}

function statsTable(diff: BuildDiff, name: string): DiffTableData {
  return {
    emptyMessage: "No stat differences",
    headers: ["Stat", "Current", name, "Change (Saved − Current)", "%"],
    label: "Stat differences",
    rows: diff.stats.map((stat) => ({
      cells: [
        statLabel(stat.key),
        numberText(stat.base_value),
        numberText(stat.target_value),
        signedText(stat.delta),
        relativeText(stat.relative_delta),
      ],
      key: stat.key,
      kind: undefined,
    })),
  };
}

function itemsTable(diff: BuildDiff, name: string): DiffTableData {
  return {
    emptyMessage: "No structural differences",
    headers: ["Slot", "Change", "Current", name],
    label: "Item differences",
    rows: diff.items.map((item) => ({
      cells: [
        item.slot,
        KIND_LABELS[item.kind],
        itemText(item.base_summary, item.base_active, false),
        itemText(item.target_summary, item.target_active, item.kind === "changed"),
      ],
      key: item.slot,
      kind: item.kind,
    })),
  };
}

function configTable(diff: BuildDiff, name: string): DiffTableData {
  return {
    emptyMessage: "No structural differences",
    headers: ["Option", "Change", "Current", name],
    label: "Config differences",
    rows: diff.config.map((input) => ({
      cells: [
        input.key,
        KIND_LABELS[input.kind],
        optionalText(input.base_value),
        optionalText(input.target_value),
      ],
      key: input.key,
      kind: input.kind,
    })),
  };
}

function nodeLine(sign: string, verb: string, nodes: readonly number[]): readonly string[] {
  if (nodes.length === 0) {
    return [];
  }
  return [`${sign}${nodes.length} ${verb}: ${nodes.join(", ")}`];
}

function classLines(tree: TreeSpecDiff): readonly string[] {
  const lines: string[] = [];
  if (tree.class_changed) {
    lines.push("Class changed");
  }
  if (tree.ascendancy_changed) {
    lines.push("Ascendancy changed");
  }
  return lines;
}

/** One line for each tree change. */
function treeLines(tree: TreeSpecDiff): readonly string[] {
  return [
    ...classLines(tree),
    ...nodeLine("+", "added", tree.added_nodes),
    ...nodeLine("-", "removed", tree.removed_nodes),
    ...tree.added_masteries.map(([node, effect]) => `Mastery ${node}: + effect ${effect}`),
    ...tree.removed_masteries.map(([node, effect]) => `Mastery ${node}: - effect ${effect}`),
    ...tree.changed_masteries.map(
      (change) => `Mastery ${change.node_id}: effect ${change.from_effect} → ${change.to_effect}`,
    ),
    ...tree.changed_overrides.map((node) => `Node ${node}: other attribute or tattoo`),
    ...tree.weapon_set_diffs.map(
      (set) =>
        `Weapon set ${set.set_number}: +${set.added_nodes.length} / -${set.removed_nodes.length}`,
    ),
  ];
}

function changeText(label: string, from: boolean | null, to: boolean | null): readonly string[] {
  if (from === to) {
    return [];
  }
  return [`${label} ${flagText(from)} → ${flagText(to)}`];
}

function gemText(gem: GemDiff): string {
  const parts = [`${gem.name}: ${KIND_LABELS[gem.kind]}`];
  if (gem.base_level !== gem.target_level) {
    parts.push(`Lv ${optionalText(gem.base_level)} → ${optionalText(gem.target_level)}`);
  }
  if (gem.base_quality !== gem.target_quality) {
    parts.push(`Q ${optionalText(gem.base_quality)} → ${optionalText(gem.target_quality)}`);
  }
  if (gem.kind === "changed") {
    parts.push(...changeText("Enabled", gem.base_enabled, gem.target_enabled));
  }
  return parts.join(" · ");
}

/** Enabled and Full DPS changes of a group in both builds. */
function groupFlags(group: SkillGroupDiff): string {
  if (group.kind !== "changed") {
    return "";
  }
  return [
    ...changeText("Enabled", group.base_enabled, group.target_enabled),
    ...changeText("Full DPS", group.base_full_dps, group.target_full_dps),
  ].join(" · ");
}

type SectionName = "Config" | "Items" | "Skills" | "Stats" | "Tree";

const SECTIONS: readonly SectionName[] = ["Stats", "Tree", "Items", "Skills", "Config"];

const SECTION_COUNTS: Readonly<Record<SectionName, (diff: BuildDiff) => number>> = {
  Config: (diff) => diff.config.length,
  Items: (diff) => diff.items.length,
  Skills: (diff) => diff.skills.length,
  Stats: (diff) => diff.stats.length,
  Tree: (diff) => treeLines(diff.tree).length,
};

function sectionCount(diff: BuildDiff, section: SectionName): number {
  return SECTION_COUNTS[section](diff);
}

export {
  KIND_LABELS,
  SECTIONS,
  configTable,
  gemText,
  groupFlags,
  itemsTable,
  sectionCount,
  statsTable,
  treeLines,
};
export type { DiffTableData, SectionName };
