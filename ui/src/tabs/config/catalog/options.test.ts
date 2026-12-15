// Counts read clearer as literals, and the payloads use null.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

import { describe, expect, it } from "vitest";
import type { BuildView } from "../../../backend/types";
import type { ConfigOption } from "../../../backend/types/config";
import type { OptionRow } from "./options";
import { demoBuild } from "../../../backend/mock-demo";
import { optionRows } from "./options";

const COUNT: ConfigOption = {
  choices: [],
  compare_show_all_excluded: false,
  default: null,
  hide_if_invalid: false,
  id: "7",
  kind: "count",
  label: "Time spent stationary",
  name: "conditionStationary",
  placeholder: null,
  show_all_excluded: false,
  tooltip: null,
};

const LIST: ConfigOption = {
  ...COUNT,
  choices: [
    { boss_damage_type: null, label: "None", tooltip: null, value: 0 },
    { boss_damage_type: null, label: "Act 10", tooltip: null, value: -60 },
    { boss_damage_type: null, label: "Two lines", tooltip: null, value: "One\n\tTwo" },
  ],
  default: -60,
  kind: "list",
  name: "resistancePenalty",
};

function rowOf(option: ConfigOption, build: Partial<BuildView>): OptionRow | undefined {
  const view = { ...demoBuild("poe1", true), ...build };
  return optionRows({ column: 1, headings: [], name: "General", options: [option] }, view)[0];
}

function saved(name: string, value: string): Pick<BuildView, "config"> {
  return { config: [{ kind: "text", name, value }] };
}

describe(optionRows, () => {
  it("marks a saved value that differs from the default as changed", () => {
    expect(rowOf(COUNT, {})?.value.changed).toBe(false);
    expect(rowOf(COUNT, saved("conditionStationary", "4"))?.value.changed).toBe(true);
  });

  it("shows the default of a list, and numbers and multi-line choices of a build file", () => {
    const visible = { visible_config_options: ["7"] };
    expect(rowOf(LIST, visible)?.value.shown).toBe("-60");
    const none = rowOf(LIST, { ...visible, ...saved("resistancePenalty", "0") });
    expect(none?.value).toMatchObject({ changed: true, shown: "0" });
    const lines = rowOf(LIST, { ...visible, ...saved("resistancePenalty", "One  Two") });
    expect(lines?.value.shown).toBe("One\n\tTwo");
  });

  it("reads a number that an older build saved as a boolean", () => {
    expect(rowOf(COUNT, saved("conditionStationary", "true"))?.value.shown).toBe("1");
  });

  it("takes the placeholder of the build before the one of the option", () => {
    const option = { ...COUNT, placeholder: 5 };
    const visible = { visible_config_options: ["7"] };
    expect(rowOf(option, visible)?.value.placeholder).toBe("5");
    const hint = { kind: "number" as const, name: "conditionStationary", value: "9" };
    expect(rowOf(option, { ...visible, config_placeholders: [hint] })?.value.placeholder).toBe("9");
  });
});
