import type { ConfigHeading, ConfigSection } from "../../../backend/types/config";
import type { BuildView } from "../../../backend/types";
import type { OptionRow } from "./options";
import { optionRows } from "./options";

/** An option row that shows. */
interface VisibleOption extends OptionRow {
  /** Whether the build does not use the option although it has a changed value. */
  readonly invalid: boolean;
}

type CatalogRow = ConfigHeading | VisibleOption;

interface CatalogSection {
  readonly name: string;
  readonly column: number | null;
  readonly rows: readonly CatalogRow[];
}

interface OptionFilter {
  readonly query: string;
  /** Whether "Show All Configurations" is on. */
  readonly showAll: boolean;
}

const NONE = 0;
const CUSTOM_MODIFIERS_SECTION = "Custom Modifiers";

type Eligibility = (id: string, excluded: boolean) => boolean;

/** Upstream matches the label, and `|` separates alternatives. */
function labelMatcher(query: string): (label: string) => boolean {
  const needles = query.trim().toLowerCase().split("|").filter(Boolean);
  return (label) =>
    needles.length === NONE || needles.some((needle) => label.toLowerCase().includes(needle));
}

function isHeading(row: CatalogRow): row is ConfigHeading {
  return !("option" in row);
}

/** Whether a row shows without a changed value: the build uses it, or Show All exposes it. */
function eligibility(
  build: BuildView,
  showAll: boolean,
): (id: string, excluded: boolean) => boolean {
  const used = new Set(build.visible_config_options);
  return (id, excluded) => used.has(id) || (showAll && !excluded);
}

/** The option row, if it shows: a hidden invalid option and a row that the search misses do not. */
function shownOption(
  row: OptionRow,
  eligible: Eligibility,
  matches: (label: string) => boolean,
): readonly VisibleOption[] {
  const invalid = !eligible(row.option.id, row.option.show_all_excluded);
  const hidden = invalid && (row.option.hide_if_invalid || !row.value.changed);
  if (hidden || !matches(row.option.label)) {
    return [];
  }
  return [{ ...row, invalid }];
}

function joined(
  headings: readonly CatalogRow[],
  options: readonly VisibleOption[],
): readonly CatalogRow[] {
  return [...headings, ...options];
}

/** The rows of a section that show, in upstream order. */
function sectionRows(
  section: ConfigSection,
  build: BuildView,
  { query, showAll }: OptionFilter,
): readonly CatalogRow[] {
  const eligible = eligibility(build, showAll);
  const matches = labelMatcher(query);
  const headings = section.headings.filter(
    (heading) => matches(heading.label) && eligible(heading.id, heading.show_all_excluded),
  );
  function headingsAt(before: number): readonly CatalogRow[] {
    return headings.filter((heading) => heading.before === before);
  }
  const rows = optionRows(section, build).flatMap((row, index) =>
    joined(headingsAt(index), shownOption(row, eligible, matches)),
  );
  return [...rows, ...headingsAt(section.options.length)];
}

/**
 * The rows that show in each section, in upstream order: the rows that the build uses, the rows
 * that Show All exposes, and the options with a changed value that the build does not use, which
 * are invalid. Sections without rows are left out, except `Custom Modifiers`, which stays visible
 * at its upstream position regardless of search.
 */
function visibleSections(
  sections: readonly ConfigSection[],
  build: BuildView,
  filter: OptionFilter,
): readonly CatalogSection[] {
  return sections.flatMap((section) => {
    if (section.name === CUSTOM_MODIFIERS_SECTION) {
      return [{ column: section.column, name: section.name, rows: [] }];
    }
    const rows = sectionRows(section, build, filter);
    if (rows.length === NONE) {
      return [];
    }
    return [{ column: section.column, name: section.name, rows }];
  });
}

export { CUSTOM_MODIFIERS_SECTION, isHeading, visibleSections };
export type { CatalogRow, CatalogSection, VisibleOption };
