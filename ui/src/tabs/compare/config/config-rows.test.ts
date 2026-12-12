// Option names and values read clearer as literals.
/* oxlint-disable unicorn/no-null */

import type { ConfigOption, ConfigSection } from "../../../backend/types/config";
import { describe, expect, it } from "vitest";
import type { BuildView } from "../../../backend/types";
import { compareConfigSections } from "./config-rows";
import { demoBuild } from "../../../backend/mock-demo";

function option(name: string, kind: ConfigOption["kind"], hide = false): ConfigOption {
  return {
    choices: [],
    default: null,
    heading: null,
    hide_if_invalid: hide,
    id: name,
    kind,
    label: `${name}:`,
    name,
    placeholder: null,
    tooltip: null,
  };
}

const SECTIONS: readonly ConfigSection[] = [
  {
    name: "Combat",
    options: [option("power", "check"), option("level", "count"), option("hidden", "check", true)],
  },
  { name: "Custom Modifiers", options: [option("custom", "check")] },
];

function build(config: BuildView["config"], used: readonly string[] = []): BuildView {
  return { ...demoBuild("poe1", true), config, visible_config_options: used };
}

function rows(sections: ReturnType<typeof compareConfigSections>): (readonly [string, boolean])[] {
  return sections.flatMap(({ rows: each }) =>
    each.map((row) => [row.option.name, row.differs] as const),
  );
}

describe("config comparison rows", () => {
  it("lists the differing options first, and equal no-input values do not differ", () => {
    const primary = build([{ kind: "number", name: "level", value: "0" }], ["power", "level"]);
    const compared = build([{ kind: "bool", name: "power", value: "true" }]);
    const filter = { query: "", showAll: false };
    expect(rows(compareConfigSections(SECTIONS, { compared, primary }, filter))).toStrictEqual([
      ["power", true],
      ["level", false],
    ]);
  });

  it("shows all options but the hidden ones and the skipped sections with Show All", () => {
    const primary = build([]);
    const filter = { query: "", showAll: true };
    expect(
      rows(compareConfigSections(SECTIONS, { compared: primary, primary }, filter)),
    ).toStrictEqual([
      ["power", false],
      ["level", false],
    ]);
    const searched = { query: "lev", showAll: true };
    expect(
      rows(compareConfigSections(SECTIONS, { compared: primary, primary }, searched)),
    ).toStrictEqual([["level", false]]);
  });
});
