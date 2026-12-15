// Stat changes read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

// Maps are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { GemOption, GemRankEntry } from "../../../../backend/types";
import { describe, expect, it } from "vitest";
import { gemMark, offeredGems, orderGems } from "./gem-list";
import type { GemSort } from "./gem-list";
import { NEW_TAB_VISIBILITY } from "../../ranking/format-rank";

function gem(
  name: string,
  tags: readonly string[],
  listing: GemOption["listing"] = "listed",
): GemOption {
  return {
    can_imbue: false,
    color: "int",
    default_level: 20,
    gem_id: `Gems/${name}`,
    is_exceptional: false,
    is_support: tags.includes("support"),
    level_requirement: 1,
    listing,
    name,
    skill_id: name,
    tags,
  };
}

const GEMS: readonly GemOption[] = [
  gem("Arc", ["grants_active_skill", "spell"]),
  gem("Anger", ["aura", "grants_active_skill"]),
  gem("Fireball", ["grants_active_skill", "spell"]),
  gem("Added Fire", ["support"]),
  gem("Controlled", ["support"]),
  gem("Weaken", ["support"]),
  gem("Imbued", ["support"], "imbued"),
];

function entry(name: string, isSupport: boolean, delta: number | null): GemRankEntry {
  return { delta, gem_id: `Gems/${name}`, is_support: isSupport, name };
}

const ENTRIES = [
  entry("Controlled", true, 50),
  entry("Added Fire", true, 20),
  entry("Weaken", true, -10),
  entry("Anger", false, 30),
];

function sortOf(byDps: boolean, entries: readonly GemRankEntry[] = ENTRIES): GemSort {
  return { byDps, entries: new Map(entries.map((each) => [each.gem_id, each])) };
}

function names(gems: readonly Pick<GemOption, "name">[]): readonly string[] {
  return gems.map(({ name }) => name);
}

/** The names of the offered gems in the order of `sort`, for `query`. */
function ordered(query: string, sort: GemSort): readonly string[] {
  const offered = offeredGems(GEMS, undefined, NEW_TAB_VISIBILITY);
  return names(orderGems(offered, query, sort));
}

describe("gem combobox list", () => {
  it("offers every gem but the imbued-only gems, or the gems of the A or S button", () => {
    expect(names(offeredGems(GEMS, undefined, NEW_TAB_VISIBILITY))).not.toContain("Imbued");
    const actives = offeredGems(GEMS, "grants_active_skill", NEW_TAB_VISIBILITY);
    expect(names(actives)).toStrictEqual(["Arc", "Anger", "Fireball"]);
    const supports = offeredGems(GEMS, "support", NEW_TAB_VISIBILITY);
    expect(names(supports)).toStrictEqual(["Added Fire", "Controlled", "Weaken"]);
  });

  it("lists the supports of the group first by DPS, then every other gem", () => {
    expect(ordered("", sortOf(true))).toStrictEqual([
      "Controlled",
      "Added Fire",
      "Weaken",
      "Anger",
      "Arc",
      "Fireball",
    ]);
  });

  it("sorts by name after the supports without Sort gems by DPS", () => {
    expect(ordered("", sortOf(false))).toStrictEqual([
      "Added Fire",
      "Controlled",
      "Weaken",
      "Anger",
      "Arc",
      "Fireball",
    ]);
  });

  it("keeps the search order before the sort", () => {
    // A one-word name that starts with the letter, the start of a name, then a part of a name.
    expect(ordered("a", sortOf(true))).toStrictEqual([
      "Anger",
      "Arc",
      "Added Fire",
      "Weaken",
      "Fireball",
    ]);
  });

  it("marks a support with a check mark and a global effect with a plus", () => {
    const sort = sortOf(true);
    expect(gemMark(gem("Controlled", ["support"]), sort)).toStrictEqual({
      direction: "positive",
      kind: "check",
    });
    expect(gemMark(gem("Weaken", ["support"]), sort)?.direction).toBe("negative");
    expect(gemMark(gem("Anger", []), sort)).toStrictEqual({ direction: "positive", kind: "plus" });
    expect(gemMark(gem("Arc", []), sort)).toBeUndefined();
  });

  it("marks a gem without a stat change in yellow, and a gem without a delta with nothing", () => {
    const arc = gem("Arc", []);
    const same = sortOf(true, [entry("Arc", false, 0)]);
    expect(gemMark(arc, same)?.direction).toBe("neutral");
    const unknown = sortOf(true, [entry("Arc", false, null)]);
    expect(gemMark(arc, unknown)).toBeUndefined();
  });
});
