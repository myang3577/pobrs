// Levels read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Sets and destructured tuples are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { describe, expect, it } from "vitest";
import type { GemOption } from "../../../../backend/types";
import type { GemOptions } from "../../../../backend/types/gems";
import { NEW_TAB_GEM_OPTIONS } from "../../options/gem-option-choices";
import { isListed } from "./gem-search";

type Listed = Pick<GemOption, "is_exceptional" | "is_support" | "level_requirement" | "listing">;

const ACTIVE: Listed = {
  is_exceptional: false,
  is_support: false,
  level_requirement: 12,
  listing: "listed",
};
const SUPPORT: Listed = { ...ACTIVE, is_support: true };
const EXCEPTIONAL: Listed = { ...SUPPORT, is_exceptional: true };
const LEGACY: Listed = { ...SUPPORT, listing: "legacy" };

/** The listed gems of `ACTIVE`, `SUPPORT`, `EXCEPTIONAL`, and `LEGACY`, by index. */
function listed(patch: Partial<GemOptions>, characterLevel = 90): readonly number[] {
  const visibility = { characterLevel, options: { ...NEW_TAB_GEM_OPTIONS, ...patch } };
  return [ACTIVE, SUPPORT, EXCEPTIONAL, LEGACY]
    .map((gem, index) => ({ gem, index }))
    .filter(({ gem }) => isListed(gem, visibility))
    .map(({ index }) => index);
}

describe("gems that the Gem Options list", () => {
  it("lists legacy gems only when asked", () => {
    expect(listed({})).toStrictEqual([0, 1, 2]);
    expect(listed({ show_legacy_gems: true })).toStrictEqual([0, 1, 2, 3]);
  });

  it("filters the supports by kind as each game does", () => {
    expect(listed({ show_support_gem_types: "NORMAL" })).toStrictEqual([0, 1]);
    // PoE 1 Exceptional lists the exceptional gems only, PoE 2 Lineage keeps the active gems.
    expect(listed({ show_support_gem_types: "EXCEPTIONAL" })).toStrictEqual([2]);
    expect(listed({ show_support_gem_types: "LINEAGE" })).toStrictEqual([0, 2]);
  });

  it("hides the gems above the character level with Match Character Level", () => {
    expect(listed({ default_gem_level: "characterLevel" }, 11)).toStrictEqual([]);
    expect(listed({ default_gem_level: "characterLevel" }, 12)).toStrictEqual([0, 1, 2]);
    expect(listed({ default_gem_level: "normalMaximum" }, 11)).toStrictEqual([0, 1, 2]);
  });
});
