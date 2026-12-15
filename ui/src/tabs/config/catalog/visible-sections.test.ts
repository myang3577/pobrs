// Option ids and counts read clearer as literals, and the payloads use null.
/* oxlint-disable unicorn/no-null */

import type { ConfigOption, ConfigSection } from "../../../backend/types/config";
import { describe, expect, it } from "vitest";
import { isHeading, visibleSections } from "./visible-sections";
import type { BuildView } from "../../../backend/types";
import type { CatalogRow } from "./visible-sections";
import { demoBuild } from "../../../backend/mock-demo";

function option(id: string, extra: Partial<ConfigOption> = {}): ConfigOption {
  return {
    choices: [],
    compare_show_all_excluded: false,
    default: 0,
    hide_if_invalid: false,
    id,
    kind: "count",
    label: `Option ${id}`,
    name: `option${id}`,
    placeholder: null,
    show_all_excluded: false,
    tooltip: null,
    ...extra,
  };
}

const SECTION: ConfigSection = {
  column: 2,
  headings: [{ before: 1, id: "h", label: "Unhinge:", show_all_excluded: true }],
  name: "Skill Options",
  options: [
    option("1"),
    option("2", { show_all_excluded: true }),
    option("3", { hide_if_invalid: true }),
  ],
};

function labelOf(row: CatalogRow): string {
  if (isHeading(row)) {
    return row.label;
  }
  if (row.invalid) {
    return `${row.option.label} (invalid)`;
  }
  return row.option.label;
}

function labels(build: Partial<BuildView>, query = "", showAll = false): readonly string[] {
  const view = { ...demoBuild("poe1", true), ...build };
  return visibleSections([SECTION], view, { query, showAll }).flatMap(({ rows }) =>
    rows.map((row) => labelOf(row)),
  );
}

function saved(...ids: readonly string[]): Pick<BuildView, "config"> {
  return { config: ids.map((id) => ({ kind: "number", name: `option${id}`, value: "4" })) };
}

describe(visibleSections, () => {
  it("shows the rows that the build uses, with a heading at its place", () => {
    expect(labels({ visible_config_options: ["1", "h", "2"] })).toStrictEqual([
      "Option 1",
      "Unhinge:",
      "Option 2",
    ]);
    expect(labels({ visible_config_options: [] })).toStrictEqual([]);
  });

  it("marks a changed option that the build does not use as invalid", () => {
    expect(labels({ ...saved("1", "3"), visible_config_options: [] })).toStrictEqual([
      "Option 1 (invalid)",
    ]);
  });

  it("exposes the rows that Show All does not exclude", () => {
    expect(labels({ visible_config_options: [] }, "", true)).toStrictEqual([
      "Option 1",
      "Option 3",
    ]);
  });

  it("matches the label of each row, with alternatives", () => {
    const used = { visible_config_options: ["1", "h", "2"] };
    expect(labels(used, "unhinge")).toStrictEqual(["Unhinge:"]);
    expect(labels(used, "option 2|unhinge")).toStrictEqual(["Unhinge:", "Option 2"]);
  });
});
