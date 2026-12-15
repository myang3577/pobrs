// The rows of the config comparison of upstream `CompareTab:LayoutConfigView`.

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ConfigOption, ConfigSection } from "../../../backend/types/config";
import type { BuildView } from "../../../backend/types";
import type { OptionRow } from "../../config/catalog/options";
import { optionRows } from "../../config/catalog/options";

/** Sections that the comparison leaves out, as upstream does. */
const SKIPPED_SECTIONS: ReadonlySet<string> = new Set([
  "Custom Modifiers",
  "Map Modifiers and Player Debuffs",
]);

const NONE = 0;

type OptionValue = OptionRow["value"];

/** An option with its value in both builds. */
interface CompareConfigRow {
  readonly option: ConfigOption;
  readonly primary: OptionValue;
  readonly compared: OptionValue;
  /** Whether the builds set the option to values that differ. */
  readonly differs: boolean;
}

interface CompareConfigSection {
  readonly name: string;
  /** Preferred column of the section, numbered from one. */
  readonly column: number | null;
  /** The rows that differ first, then the others. */
  readonly rows: readonly CompareConfigRow[];
}

interface CompareConfigFilter {
  readonly query: string;
  /** "Show All Configurations": the options that neither build uses show as well. */
  readonly showAll: boolean;
}

/** The saved value, with the value of no input for none, as `NormalizeConfigVals` has it. */
function normalized(option: ConfigOption, value: OptionValue): string {
  const { saved } = value;
  if (option.kind === "check") {
    return String(saved === "true");
  }
  if (option.kind === "list") {
    return saved ?? "";
  }
  return String(Number(saved ?? NONE));
}

interface SectionRows {
  readonly name: string;
  readonly column: number | null;
  readonly rows: readonly OptionRow[];
}

/** The rows of each section that match the search. */
function sectionRows(
  sections: readonly ConfigSection[],
  build: BuildView,
  query: string,
): readonly SectionRows[] {
  const needle = query.trim().toLowerCase();
  return sections.map((section) => ({
    column: section.column,
    name: section.name,
    rows: optionRows(section, build).filter(({ option }) =>
      [section.name, option.name, option.label, ...option.choices.map(({ label }) => label)].some(
        (text) => text.toLowerCase().includes(needle),
      ),
    ),
  }));
}

/** The rows of both builds, by option ID. */
function rowsById(sections: readonly SectionRows[]): Map<string, OptionRow> {
  return new Map(sections.flatMap(({ rows }) => rows.map((row) => [row.option.id, row] as const)));
}

/**
 * The sections of the comparison: in each, the options whose values differ, then the options that
 * either build uses, or all options with "Show All Configurations".
 */
function compareConfigSections(
  sections: readonly ConfigSection[],
  builds: { readonly primary: BuildView; readonly compared: BuildView },
  { query, showAll }: CompareConfigFilter,
): readonly CompareConfigSection[] {
  const kept = sections.filter(({ name }) => !SKIPPED_SECTIONS.has(name));
  const comparedRows = rowsById(sectionRows(kept, builds.compared, query));
  const used = new Set([
    ...builds.primary.visible_config_options,
    ...builds.compared.visible_config_options,
  ]);
  return sectionRows(kept, builds.primary, query)
    .map(({ column, name, rows }) => {
      const merged = rows.flatMap(({ option, value }) => {
        const compared = comparedRows.get(option.id);
        if (compared === undefined) {
          return [];
        }
        const differs = normalized(option, value) !== normalized(option, compared.value);
        return [{ compared: compared.value, differs, option, primary: value }];
      });
      const differing = merged.filter(({ differs }) => differs);
      const common = merged.filter(
        ({ differs, option }) =>
          !differs && (used.has(option.id) || (showAll && !option.compare_show_all_excluded)),
      );
      return { column, name, rows: [...differing, ...common] };
    })
    .filter(({ rows }) => rows.length > NONE);
}

export { compareConfigSections };
export type { CompareConfigRow, CompareConfigSection };
