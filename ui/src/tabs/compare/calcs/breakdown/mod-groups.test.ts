// Values and sources read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { describe, expect, it } from "vitest";
import type { BreakdownEntry } from "../../../../backend/types";
import { groupMods } from "./mod-groups";

function mod(source: string, value: number): BreakdownEntry {
  return { mod_name: "Life", mod_type: "BASE", primary: true, source, value };
}

describe("modifier groups of the Calcs comparison", () => {
  it("splits the modifiers by source, name, and type, highest value first", () => {
    const groups = groupMods(
      [mod("Tree:Thick Skin", 10), mod("Item:Band", 20), mod("Base", 50)],
      [mod("Base", 60), mod("Item:Loop", 30), mod("Tree:Thick Skin", 10)],
    );
    expect(
      groups.common.map(({ compared, primary }) => [primary.source, primary.value, compared.value]),
    ).toStrictEqual([
      ["Base", 50, 60],
      ["Tree:Thick Skin", 10, 10],
    ]);
    expect(groups.primaryOnly.map(({ source }) => source)).toStrictEqual(["Item:Band"]);
    expect(groups.comparedOnly.map(({ source }) => source)).toStrictEqual(["Item:Loop"]);
  });
});
