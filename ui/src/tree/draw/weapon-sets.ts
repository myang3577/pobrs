// Weapon sets are numbered 1, 2, and 3, as in the build file.
/* oxlint-disable eslint/no-magic-numbers */

// Node sets are read-only here, but the rule does not accept `ReadonlySet`.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { NodeStyle } from "./node-frames";

/** A passive tree weapon set of `PoE` 2. */
type WeaponSet = 1 | 2 | 3;

/** The nodes allocated for each weapon set. A node outside all sets belongs to the main tree. */
interface WeaponSetNodes {
  readonly set1: ReadonlySet<number>;
  readonly set2: ReadonlySet<number>;
  readonly set3: ReadonlySet<number>;
}

/** The colors of an allocated edge and node of a weapon set. */
const WEAPON_SET_COLORS: Readonly<
  Record<WeaponSet, { readonly edge: string; readonly node: string }>
> = {
  1: { edge: "#e86a4a", node: "#ff9a7a" },
  2: { edge: "#4ad69d", node: "#8cf0c6" },
  3: { edge: "#40a0ff", node: "#80c4ff" },
};

const NO_NODES: ReadonlySet<number> = new Set();
const NO_WEAPON_SETS: WeaponSetNodes = { set1: NO_NODES, set2: NO_NODES, set3: NO_NODES };

/** The weapon set that holds the node. The lowest set wins if more than one lists it. */
function weaponSetOf(sets: WeaponSetNodes, nodeId: number): WeaponSet | undefined {
  if (sets.set1.has(nodeId)) {
    return 1;
  }
  if (sets.set2.has(nodeId)) {
    return 2;
  }
  if (sets.set3.has(nodeId)) {
    return 3;
  }
  return undefined;
}

/**
 * The weapon set of an allocated edge. An edge between a weapon set node and a main tree node
 * takes the set of the weapon set node, because the set path hangs off the main tree.
 */
function edgeWeaponSet(sets: WeaponSetNodes, from: number, to: number): WeaponSet | undefined {
  return weaponSetOf(sets, from) ?? weaponSetOf(sets, to);
}

/** The style of an allocated node of the weapon set. */
function weaponSetStyle(set: WeaponSet, gap: string): NodeStyle {
  const colors = WEAPON_SET_COLORS[set];
  return { fill: colors.node, frame: colors.edge, gap };
}

export { NO_WEAPON_SETS, WEAPON_SET_COLORS, edgeWeaponSet, weaponSetOf, weaponSetStyle };
export type { WeaponSetNodes };
