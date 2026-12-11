// Search positions read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { describe, expect, it } from "vitest";
import type { GemOption } from "../../../backend/types";
import { filterGems } from "../gem-filters";

type SearchGem = Pick<GemOption, "color" | "listing" | "is_support" | "name" | "tags">;

function gem(name: string, tags: readonly string[], isSupport = false): SearchGem {
  return { color: "int", is_support: isSupport, listing: "listed", name, tags };
}

const GEMS: readonly SearchGem[] = [
  gem("Anger", ["aura", "fire", "grants_active_skill", "intelligence"]),
  gem("Arc", ["grants_active_skill", "intelligence", "lightning", "spell"]),
  gem("Arctic Armour", ["cold", "grants_active_skill"]),
  gem("Cold to Fire", ["cold", "fire", "support"], true),
  gem("Dark Pact", ["area", "grants_active_skill", "spell"]),
  gem("Fireball", ["fire", "grants_active_skill", "spell"]),
  gem("Hypothermia", ["cold", "support"], true),
  gem("Wall of Force", ["area", "grants_active_skill"]),
];

function search(query: string): readonly string[] {
  return filterGems(GEMS, { color: "all", kind: "all", legacy: false, query }).map(
    ({ name }) => name,
  );
}

describe("gem search", () => {
  it("lists every gem without a search", () => {
    expect(search("")).toHaveLength(GEMS.length);
  });

  it("lists the exact name first, then the start of a name, then a part of a name", () => {
    expect(search("arc")).toStrictEqual(["Arc", "Arctic Armour"]);
    expect(search("a").slice(0, 2)).toStrictEqual(["Anger", "Arc"]);
    expect(search("force")).toStrictEqual(["Wall of Force"]);
  });

  it("finds a name by the first letters of its words", () => {
    expect(search("CtF")).toStrictEqual(["Cold to Fire"]);
    expect(search("wof")).toStrictEqual(["Wall of Force"]);
    expect(search("ct")).toStrictEqual(["Arctic Armour", "Dark Pact"]);
  });

  it("finds gems by an exact tag, after the gems with the name", () => {
    expect(search("fire")).toStrictEqual(["Fireball", "Cold to Fire", "Anger"]);
    expect(search("int")).toStrictEqual(["Anger", "Arc"]);
  });

  it("needs each tag after a colon, and no tag after a dash", () => {
    expect(search(":fire")).toStrictEqual(["Anger", "Cold to Fire", "Fireball"]);
    expect(search(":active:fire:-aura")).toStrictEqual(["Fireball"]);
    expect(search(":-active")).toStrictEqual(["Cold to Fire", "Hypothermia"]);
    expect(search("arc:lightning")).toStrictEqual(["Arc"]);
    expect(search(":aoe:spell")).toStrictEqual(["Dark Pact"]);
  });
});
