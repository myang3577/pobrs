// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { WEAPON_SET_COLORS, edgeWeaponSet, weaponSetOf, weaponSetStyle } from "./weapon-sets";
import { describe, expect, it } from "vitest";
import { COLORS } from "./scene/tree-draw";

const SETS = { set1: new Set([2, 3]), set2: new Set([4, 3]), set3: new Set([6]) };

describe("weapon set coloring", () => {
  it("finds the weapon set of a node, with the lowest set first", () => {
    expect(weaponSetOf(SETS, 2)).toBe(1);
    expect(weaponSetOf(SETS, 4)).toBe(2);
    expect(weaponSetOf(SETS, 6)).toBe(3);
    expect(weaponSetOf(SETS, 3)).toBe(1);
    expect(weaponSetOf(SETS, 1)).toBeUndefined();
  });

  it("gives an edge to a main tree node the set of the set node", () => {
    expect(edgeWeaponSet(SETS, 1, 2)).toBe(1);
    expect(edgeWeaponSet(SETS, 4, 1)).toBe(2);
    expect(edgeWeaponSet(SETS, 1, 6)).toBe(3);
    expect(edgeWeaponSet(SETS, 1, 5)).toBeUndefined();
  });

  it("uses colors that differ from each other and from the main tree", () => {
    const edges = [
      COLORS.allocatedEdge,
      WEAPON_SET_COLORS[1].edge,
      WEAPON_SET_COLORS[2].edge,
      WEAPON_SET_COLORS[3].edge,
    ];
    expect(new Set(edges).size).toBe(4);
    expect(WEAPON_SET_COLORS[1].edge).toBe("#e86a4a");
    expect(WEAPON_SET_COLORS[2].edge).toBe("#4ad69d");
    expect(WEAPON_SET_COLORS[3].edge).toBe("#40a0ff");
    expect(weaponSetStyle(3, "#000")).toStrictEqual({
      fill: WEAPON_SET_COLORS[3].node,
      frame: WEAPON_SET_COLORS[3].edge,
      gap: "#000",
    });
  });
});
