// Sidebar rows, stat formula components, Full DPS rows, and Calcs skill inspection payloads.

import type { NonFiniteKind, StatMap } from "./index";
import type { SkillChoices, SkillChoicesUpdate } from "./skill-choices";

/** Display unit of a stat formula component. */
type BreakdownUnit = "multiplier" | "number" | "per_second" | "percent";

/** One input or intermediate value of a stat formula. */
interface BreakdownComponent {
  readonly label: string;
  readonly value: number;
  readonly unit: BreakdownUnit;
  /** Context for the value. Absent when the label is enough. */
  readonly detail?: string | undefined;
}

/** Contribution of one skill to Full DPS. */
interface FullDpsSkillRow {
  /** Zero-based skill group index in the active skill set. */
  readonly group_index: number;
  readonly group_label: string;
  readonly skill_name: string;
  readonly count: number;
  readonly hit_dps: number;
  readonly dot_dps: number;
  readonly combined_dps: number;
  /** Percentage of Full DPS. */
  readonly share_percent: number;
}

/** What the Calcs tab calculates. Without a group, it is the main skill. */
interface CalcsSkillTarget {
  /** Zero-based skill group index in the active skill set. */
  readonly group_index?: number;
  /** Effects that apply. Absent for `effective`. */
  readonly mode?: CalcMode;
  /** Shows the minion of the skill in place of the player. */
  readonly show_minion?: boolean;
}

/** Choices of the Calcs tab about a skill group to change. */
interface CalcsSkillChoicesInput {
  readonly groupIndex: number;
  /** 1-based index in the `active_skills` of the group. Absent keeps the active skill. */
  readonly activeSkill?: number;
  /** Choices of the active skill. */
  readonly choices: SkillChoicesUpdate;
}

/** Effects that apply to a calculation. Each mode adds effects to the one before it. */
type CalcMode = "buffed" | "combat" | "effective" | "unbuffed";

/** Text in one color. */
interface TextSpan {
  readonly text: string;
  /** Upstream color name, for example `FIRE`. */
  readonly color: string | null;
}

interface CalcCellView {
  readonly text: readonly TextSpan[];
  /** Id of the cell. `null` when it has no breakdown. */
  readonly id: string | null;
}

interface CalcRowView {
  /** `null` for the headers of the columns. */
  readonly label: string | null;
  readonly color: string | null;
  readonly cells: readonly CalcCellView[];
}

/** A part of a section that collapses on its own. */
interface CalcSubSectionView {
  /** ID in the section: the label without the characters that are not letters or digits. */
  readonly id: string;
  readonly label: string;
  /** Summary next to the label. */
  readonly extra: readonly TextSpan[];
  /** Whether it is collapsed: the state of the build, or the default of the sub-section. */
  readonly collapsed: boolean;
  /** Fixed pixel width of each value column (`colWidth`), or `null` for default width. */
  readonly col_width?: number | null | undefined;
  readonly rows: readonly CalcRowView[];
}

/** A section of the Calcs tab. */
interface CalcSectionView {
  readonly id: string;
  /** Width in columns. */
  readonly width: number;
  /** Column group: 1 is offence / 3-wide, 2 is pools, 3 is defence. */
  readonly group: number;
  /** Upstream color name of the section border/header. */
  readonly color?: string | undefined;
  readonly sub_sections: readonly CalcSubSectionView[];
}

/** Breakdown of a cell of the Calcs tab. */
interface CellBreakdown {
  readonly label: string;
  readonly parts: readonly CellBreakdownPart[];
}

interface CellBreakdownPart {
  readonly label: string | null;
  /** Breakdown that the calculation made, as upstream shows it. */
  readonly breakdown: BreakdownView | undefined;
  /** Raw modifier entries (used by Calcs comparison diffing). */
  readonly mods: readonly BreakdownEntry[];
  /** Modifier table (`Value`, `Stat`, `Skill types`, `Notes`, `Source`, `Source Name`). */
  readonly mod_table?: BreakdownTableView | undefined;
}

/** A breakdown of the Calcs tab: text lines and tables of upstream. */
interface BreakdownView {
  readonly lines: readonly (readonly TextSpan[])[];
  readonly tables: readonly BreakdownTableView[];
  /** Radius of an area, in tenths of a metre. `null` without an area. */
  readonly radius: number | null;
}

/** Column header metadata of a breakdown table. */
interface BreakdownColumnView {
  readonly label: string;
  /** Whether numeric cells right-align (`col.right`). */
  readonly right: boolean;
}

/** Hover interaction anchored to a breakdown table cell. */
type BreakdownCellTooltip =
  | { readonly kind: "lines"; readonly lines: readonly string[] }
  | { readonly kind: "item"; readonly item_id: number }
  | { readonly kind: "passive_node"; readonly node_id: number };

/** One cell of a breakdown table. */
interface BreakdownCellView {
  readonly spans: readonly TextSpan[];
  readonly tooltip?: BreakdownCellTooltip | undefined;
}

/** A table of a breakdown. */
interface BreakdownTableView {
  readonly label: string | null;
  /** Text under the table. */
  readonly footer: string | null;
  readonly columns: readonly BreakdownColumnView[];
  /** Cells of each row. An empty cell has no spans. */
  readonly rows: readonly (readonly BreakdownCellView[])[];
}

/** Calculated stats of the build with the main skill of a `CalcsSkillTarget`. */
interface CalcsInspectView {
  readonly stats: StatMap;
  readonly non_finite_stats: Readonly<Record<string, NonFiniteKind>>;
  readonly flags: Readonly<Record<string, boolean>>;
  readonly strings: Readonly<Record<string, string>>;
  readonly full_dps_skills: readonly FullDpsSkillRow[];
  /** Choices of the skill. `null` when no gem grants it. */
  readonly skill_choices: SkillChoices | null;
  readonly warnings: readonly string[];
  readonly sections: readonly CalcSectionView[];
  /** Whether the skill has a minion to show. */
  readonly has_minion: boolean;
  /** Breakdown of the open cell. */
  readonly cell_breakdown: CellBreakdown | undefined;
}

/** Kind of numeric modifier in a stat breakdown, matching Rust `ModType`. */
type BreakdownModType = "BASE" | "FLAG" | "INC" | "LIST" | "MAX" | "MIN" | "MORE" | "OVERRIDE";

/** One evaluated modifier contributor or inherent base value in a stat breakdown. */
interface BreakdownEntry {
  readonly mod_name: string;
  readonly mod_type: BreakdownModType;
  readonly value: number;
  readonly source: string;
  readonly primary: boolean;
}

/** Modifier contributors and calculated totals for one output stat. */
interface StatBreakdown {
  readonly stat_key: string;
  readonly final_value: number;
  readonly base_total: number;
  readonly inc_total: number;
  readonly more_mult: number;
  readonly post_scaling_total: number;
  readonly override_value: number | null;
  readonly entries: readonly BreakdownEntry[];
  /** Inputs and intermediate values of a composite stat formula. */
  readonly components?: readonly BreakdownComponent[];
}

/** A row of the sidebar. */
interface SidebarRow {
  /** Output name, for example `Life` or `Minion.Life`. */
  readonly key: string;
  readonly label: string;
  /** Upstream color name of the label, for example `FIRE`. */
  readonly color: string | null;
  /** Formatted value. */
  readonly text: string;
  /** Text in parentheses after the value. */
  readonly note: string | null;
  /** Line under a Full DPS skill row: the part of the skill, or the minion and its skill. */
  readonly skill_part: string | null;
  /** The skill that has the best effect of a Full DPS row, shown as "from X" under the row. */
  readonly source: string | null;
  /** Whether the value is bad, for example a negative resistance. */
  readonly negative: boolean;
  /**
   * Breakdown of the value, with the prefix of the actor, for example `Minion.Life`. `null` when
   * no Calcs cell shows it.
   */
  readonly breakdown: string | null;
  /** Factor from a difference of the stat to the difference that shows. */
  readonly scale: number;
  readonly lower_is_better: boolean;
}

/** Rows of the stat list of one actor in blocks, with a gap between two blocks. */
type SidebarBlocks = readonly (readonly SidebarRow[])[];

interface SidebarView {
  /** Rows of the minion of the main skill. `null` without a minion. */
  readonly minion: SidebarBlocks | null;
  readonly player: SidebarBlocks;
  /** Whether the main skill cannot be used. */
  readonly skill_disabled: boolean;
  /** Problems of the build. */
  readonly warnings: readonly string[];
}

export type {
  BreakdownCellTooltip,
  BreakdownCellView,
  BreakdownColumnView,
  BreakdownTableView,
  BreakdownView,
  CalcCellView,
  CalcMode,
  CalcRowView,
  CalcSectionView,
  CalcSubSectionView,
  CellBreakdown,
  CellBreakdownPart,
  TextSpan,
  BreakdownComponent,
  BreakdownEntry,
  BreakdownModType,
  BreakdownUnit,
  CalcsInspectView,
  CalcsSkillChoicesInput,
  CalcsSkillTarget,
  FullDpsSkillRow,
  SidebarBlocks,
  SidebarRow,
  SidebarView,
  StatBreakdown,
};
