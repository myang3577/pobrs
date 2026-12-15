import { BENCH_LIFE, LIFE, STRENGTH } from "../affix/affix-slot-fixture";
import { describe, expect, it } from "vitest";
import { entryTag, modifierEntries, modifierSources } from "./add-modifier";

function labels(sources: ReturnType<typeof modifierSources>): readonly string[] {
  return sources.map((source) => source.label);
}

describe("add Modifier to Item sources and modifiers", () => {
  it("lists the PoE 1 sources of the item in upstream order, then Prefix, Suffix, and Custom", () => {
    const sources = modifierSources("poe1", ["explicit", "incursion", "master", "essence"], false);
    expect(labels(sources)).toStrictEqual([
      "Crafting Bench",
      "Essence",
      "Incursion Drop-restricted",
      "Prefix",
      "Suffix",
      "Custom",
    ]);
  });

  it("drops Prefix and Suffix for a crafted item and puts them first in PoE 2", () => {
    expect(labels(modifierSources("poe1", ["explicit", "master"], true))).toStrictEqual([
      "Crafting Bench",
      "Custom",
    ]);
    expect(labels(modifierSources("poe2", ["explicit", "desecrated"], false))).toStrictEqual([
      "Prefix",
      "Suffix",
      "Desecrated",
      "Custom",
    ]);
  });

  it("lists each tier with the upstream label of its source", () => {
    const groups = [LIFE, BENCH_LIFE, STRENGTH];
    expect(modifierEntries("prefix", groups).map((entry) => entry.label)).toStrictEqual([
      "Athlete's   [+(100-109) to maximum Life]",
      "Virile   [+(70-79) to maximum Life]",
    ]);
    expect(modifierEntries("master", groups).map((entry) => entry.label)).toStrictEqual([
      "+(45-55) to maximum Life (Prefix)",
    ]);
  });

  it("adds bench crafts as crafted lines and the others as custom lines", () => {
    expect(entryTag(BENCH_LIFE)).toBeUndefined();
    expect(entryTag(LIFE)).toBe("custom");
  });
});
