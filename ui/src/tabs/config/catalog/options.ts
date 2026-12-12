// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, ConfigValue, SetCharacterChoicesInput } from "../../../backend/types";
import type { ConfigOption, ConfigScalar, ConfigSection } from "../../../backend/types/config";

/** The value of a config option in the build. */
interface OptionValue {
  /** The saved value. `undefined` when the default applies. */
  readonly saved: string | undefined;
  /** The value that the control shows. */
  readonly shown: string;
  /** The number that an empty field stands for. */
  readonly placeholder: string;
  readonly changed: boolean;
}

interface OptionRow {
  readonly option: ConfigOption;
  readonly value: OptionValue;
}

interface VisibleSection {
  readonly name: string;
  readonly rows: readonly OptionRow[];
}

/** Successive rows below the same heading, or without a heading. */
interface RowGroup {
  /** Id of the first option. */
  readonly id: string;
  readonly heading: string | null;
  readonly rows: readonly OptionRow[];
}

interface OptionFilter {
  readonly query: string;
  /** Whether the options that the build does not use show as well. */
  readonly showAll: boolean;
}

const NONE = 0;
const LAST = -1;

type CharacterChoice = keyof SetCharacterChoicesInput;

/** Options that the build keeps outside the config set. */
const CHARACTER_CHOICES: ReadonlyMap<string, CharacterChoice> = new Map<string, CharacterChoice>([
  ["bandit", "bandit"],
  ["pantheonMajorGod", "pantheonMajor"],
  ["pantheonMinorGod", "pantheonMinor"],
]);

function savedCharacterChoice(build: BuildView, choice: CharacterChoice): string | undefined {
  switch (choice) {
    case "bandit": {
      return build.bandit ?? undefined;
    }
    case "pantheonMajor": {
      return build.pantheon_major ?? undefined;
    }
    case "pantheonMinor": {
      return build.pantheon_minor ?? undefined;
    }
    default: {
      return undefined;
    }
  }
}

/** The saved values by option name. */
function savedValues(build: BuildView): ReadonlyMap<string, string> {
  const values = new Map(build.config.map(({ name, value }) => [name, value]));
  for (const [name, choice] of CHARACTER_CHOICES) {
    const value = savedCharacterChoice(build, choice);
    if (value !== undefined) {
      values.set(name, value);
    }
  }
  return values;
}

function normalizeSpaces(text: string): string {
  return text.split(/\s+/u).join(" ").trim();
}

/** The default of an option as text. A number or a list without a default is blank. */
function defaultText(option: ConfigOption): string {
  if (option.kind === "check") {
    return String(option.default ?? false);
  }
  return String(option.default ?? "");
}

/**
 * The saved text in the form of the option. XML turns the line breaks of a choice into spaces, and
 * older builds save a number as a boolean.
 */
function normalizeSaved(option: ConfigOption, saved: string): string {
  if (option.kind === "list") {
    const text = normalizeSpaces(saved);
    const match = option.choices.find(({ value }) => normalizeSpaces(String(value)) === text);
    return String(match?.value ?? saved);
  }
  if (option.kind !== "check" && (saved === "true" || saved === "false")) {
    return String(Number(saved === "true"));
  }
  return saved;
}

function isNumber(option: ConfigOption): boolean {
  return option.kind !== "check" && option.kind !== "list";
}

function optionValue(
  option: ConfigOption,
  saved: string | undefined,
  placeholder: string,
): OptionValue {
  const fallback = defaultText(option);
  if (saved === undefined || (saved === "" && option.kind === "list")) {
    return { changed: false, placeholder, saved: undefined, shown: fallback };
  }
  const shown = normalizeSaved(option, saved);
  let unchanged = fallback;
  if (isNumber(option) && fallback === "") {
    unchanged = placeholder || "0";
  }
  return { changed: shown !== unchanged, placeholder, saved: shown, shown };
}

function matchesQuery(section: ConfigSection, option: ConfigOption, query: string): boolean {
  const needle = query.trim().toLowerCase();
  return [
    section.name,
    option.name,
    option.label,
    option.heading ?? "",
    ...option.choices.map(({ label }) => label),
  ].some((text) => text.toLowerCase().includes(needle));
}

/** Every option of the sections with its value in the build, in the order of the sections. */
function sectionRows(
  sections: readonly ConfigSection[],
  build: BuildView,
  query: string,
): readonly VisibleSection[] {
  const saved = savedValues(build);
  const hints = new Map(build.config_placeholders.map(({ name, value }) => [name, value]));
  function rowOf(option: ConfigOption): OptionRow {
    const placeholder = hints.get(option.name) ?? String(option.placeholder ?? "");
    return { option, value: optionValue(option, saved.get(option.name), placeholder) };
  }
  return sections.map((section) => ({
    name: section.name,
    rows: section.options
      .filter((option) => matchesQuery(section, option, query))
      .map((option) => rowOf(option)),
  }));
}

/**
 * The sections with the options that show: those that the build uses or that have a changed value,
 * or all. Sections without such options are left out.
 */
function visibleSections(
  sections: readonly ConfigSection[],
  build: BuildView,
  { query, showAll }: OptionFilter,
): readonly VisibleSection[] {
  const used = new Set(build.visible_config_options);
  function isShown({ option, value }: OptionRow): boolean {
    return used.has(option.id) || (!option.hide_if_invalid && (showAll || value.changed));
  }
  return sectionRows(sections, build, query)
    .map((section) => ({ name: section.name, rows: section.rows.filter((row) => isShown(row)) }))
    .filter(({ rows }) => rows.length > NONE);
}

/** The rows of a section in their order, by heading. */
function groupRows(rows: readonly OptionRow[]): readonly RowGroup[] {
  const groups: { heading: string | null; id: string; rows: OptionRow[] }[] = [];
  for (const row of rows) {
    const last = groups.at(LAST);
    if (last?.heading === row.option.heading) {
      last.rows.push(row);
    } else {
      groups.push({ heading: row.option.heading, id: row.option.id, rows: [row] });
    }
  }
  return groups;
}

function configValue(value: ConfigScalar): ConfigValue {
  if (typeof value === "boolean") {
    return { type: "bool", value };
  }
  if (typeof value === "number") {
    return { type: "number", value };
  }
  return { type: "text", value };
}

export { CHARACTER_CHOICES, configValue, defaultText, groupRows, sectionRows, visibleSections };
export type { OptionRow, RowGroup, VisibleSection };
