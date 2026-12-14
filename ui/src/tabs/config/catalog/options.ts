// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { BuildView, ConfigValue, SetCharacterChoicesInput } from "../../../backend/types";
import type {
  ConfigChoice,
  ConfigOption,
  ConfigScalar,
  ConfigSection,
} from "../../../backend/types/config";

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

type CharacterChoice = keyof SetCharacterChoicesInput;

const BOSS_PRESET = "presetBossSkills";
const NO_PRESET = "None";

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

/** The rows of the options of a section, with their values in the build. */
function optionRows(section: ConfigSection, build: BuildView): readonly OptionRow[] {
  const saved = savedValues(build);
  const hints = new Map(build.config_placeholders.map(({ name, value }) => [name, value]));
  return section.options.map((option) => {
    const placeholder = hints.get(option.name) ?? String(option.placeholder ?? "");
    return { option, value: optionValue(option, saved.get(option.name), placeholder) };
  });
}

/** The selected boss skill preset. Upstream locks the enemy damage type while one is selected. */
function selectedBossPreset(
  sections: readonly ConfigSection[],
  build: BuildView,
): ConfigChoice | undefined {
  const value = build.config.find(({ name }) => name === BOSS_PRESET)?.value;
  if (value === undefined || value === NO_PRESET) {
    return undefined;
  }
  const option = sections
    .flatMap(({ options }) => options)
    .find(({ name }) => name === BOSS_PRESET);
  return option?.choices.find((choice) => String(choice.value) === value);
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

export { CHARACTER_CHOICES, configValue, defaultText, optionRows, selectedBossPreset };
export type { OptionRow, OptionValue };
