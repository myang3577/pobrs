// Option names and values read clearer as literals.
/* oxlint-disable unicorn/no-null */

import type { ConfigOption, ConfigSection } from "../../../backend/types/config";
import { describe, expect, it } from "vitest";
import type { BuildView } from "../../../backend/types";
import { compareConfigSections } from "./config-rows";
import { demoBuild } from "../../../backend/mock-demo";

/** An option. `excluded` leaves it hidden in the Compare tab with Show All. */
function option(name: string, kind: ConfigOption["kind"], excluded = false): ConfigOption {
  return {
    choices: [],
    compare_show_all_excluded: excluded,
    default: null,
    hide_if_invalid: false,
    id: name,
    kind,
    label: `${name}:`,
    name,
    placeholder: null,
    show_all_excluded: false,
    tooltip: null,
  };
}

const SECTIONS: readonly ConfigSection[] = [
  {
    column: 1,
    headings: [],
    name: "Combat",
    options: [option("power", "check"), option("level", "count"), option("hidden", "check", true)],
  },
  { column: 1, headings: [], name: "Custom Modifiers", options: [option("custom", "check")] },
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

  it("shows all options but the excluded ones and the skipped sections with Show All", () => {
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
