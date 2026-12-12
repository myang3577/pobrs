// Gem names and indexes read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { GemView, GroupGemStates } from "../../../backend/types";
import { describe, expect, it } from "vitest";
import type { GemEntry } from "./group-matching";
import { plainGem } from "../../../testing/fixtures/gems";
import { supportHighlight } from "./support-highlight";

function gem(name: string, isSupport: boolean): GemView {
  return { ...plainGem(name), is_support: isSupport };
}

function effect(index: number | null): GroupGemStates["active_skills"][number]["effects"][number] {
  return {
    base_level: 1,
    base_quality: 0,
    color: null,
    gem: index,
    level: 1,
    name: "",
    quality: 0,
  };
}

/** The names of the highlighted entries. */
function names(set: ReadonlySet<GemEntry>): string[] {
  return [...set].map((entry) => entry.name);
}

/** The entry named `name`. */
function entryOf(entries: readonly GemEntry[], name: string): GemEntry {
  const found = entries.find((entry) => entry.name === name);
  if (found === undefined) {
    throw new Error(`no entry of ${name}`);
  }
  return found;
}

describe("support highlight of the Skills view", () => {
  const gems = [gem("Fireball", false), gem("Added Fire", true), gem("Arc", false)];
  const entries: GemEntry[] = gems.map((each) => ({
    gem: each,
    name: each.name_spec,
    status: "common",
  }));
  const imbued: GemEntry = { gem: undefined, name: "Imbued", status: "common" };
  // The support applies to Fireball only.
  const states: GroupGemStates = {
    active_skills: [
      { effects: [effect(0), effect(1)], minion: null },
      { effects: [effect(2)], minion: null },
    ],
    gems: [],
  };

  it("highlights the active gems of a support, and the supports of an active gem", () => {
    const [fireball, added, arc] = [
      entryOf(entries, "Fireball"),
      entryOf(entries, "Added Fire"),
      entryOf(entries, "Arc"),
    ];
    expect(names(supportHighlight({ entries, groupGems: gems }, states, added))).toStrictEqual([
      "Added Fire",
      "Fireball",
    ]);
    expect(names(supportHighlight({ entries, groupGems: gems }, states, fireball))).toStrictEqual([
      "Fireball",
      "Added Fire",
    ]);
    expect(names(supportHighlight({ entries, groupGems: gems }, states, arc))).toStrictEqual([]);
  });

  it("lets the imbued support support each active gem", () => {
    expect(
      names(supportHighlight({ entries: [...entries, imbued], groupGems: gems }, states, imbued)),
    ).toStrictEqual(["Imbued", "Fireball", "Arc"]);
  });
});
