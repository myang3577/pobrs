// Structural diff of two mock tree specs. Follows the Rust `compare` rules and order.

// Zero, one, and 1-based positions read clearer as literals; short ternaries keep helpers flat.
/* oxlint-disable eslint/no-magic-numbers, eslint/no-ternary */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, MasteryChange, TreeSpecDiff, WeaponSetDiff } from "../../types";

interface TreeState {
  readonly allocated: readonly number[];
  readonly masteries: BuildView["mastery_effects"];
  readonly overrides: BuildView["node_overrides"];
  /** The text of the jewel in each socket, by node ID. */
  readonly jewels: Readonly<Record<number, string>>;
  readonly weaponSet1: readonly number[];
  readonly weaponSet2: readonly number[];
  readonly className: string | null;
  readonly ascendClassName: string | null;
}

function nodeChanges(
  base: readonly number[],
  target: readonly number[],
): {
  readonly added: readonly number[];
  readonly removed: readonly number[];
  readonly shared: number;
} {
  const baseSet = new Set(base);
  const targetSet = new Set(target);
  return {
    added: [...targetSet]
      .filter((node) => !baseSet.has(node))
      .toSorted((left, right) => left - right),
    removed: [...baseSet]
      .filter((node) => !targetSet.has(node))
      .toSorted((left, right) => left - right),
    shared: [...baseSet].filter((node) => targetSet.has(node)).length,
  };
}

function weaponSetDiffs(base: TreeState, target: TreeState): readonly WeaponSetDiff[] {
  const sets = [
    { base: base.weaponSet1, set_number: 1, target: target.weaponSet1 },
    { base: base.weaponSet2, set_number: 2, target: target.weaponSet2 },
  ];
  return sets.flatMap((set) => {
    const { added, removed } = nodeChanges(set.base, set.target);
    if (added.length === 0 && removed.length === 0) {
      return [];
    }
    return [{ added_nodes: added, removed_nodes: removed, set_number: set.set_number }];
  });
}

function masteryPairs(
  from: BuildView["mastery_effects"],
  other: BuildView["mastery_effects"],
): readonly (readonly [number, number])[] {
  return Object.entries(from)
    .filter(([node]) => other[node] === undefined)
    .map(([node, effect]) => [Number(node), effect] as const)
    .toSorted(([left], [right]) => left - right);
}

function changedMasteries(
  base: BuildView["mastery_effects"],
  target: BuildView["mastery_effects"],
): readonly MasteryChange[] {
  return Object.entries(base)
    .flatMap(([node, from]) => {
      const to = target[node];
      return to === undefined || to === from
        ? []
        : [{ from_effect: from, node_id: Number(node), to_effect: to }];
    })
    .toSorted((left, right) => left.node_id - right.node_id);
}

function nameOf(state: TreeState, id: number): string | undefined {
  return state.overrides.find((entry) => entry.node_id === id)?.name;
}

/** Nodes allocated in both states whose attribute or tattoo differs. */
function changedOverrides(base: TreeState, target: TreeState): readonly number[] {
  return base.allocated
    .filter((id) => target.allocated.includes(id) && nameOf(base, id) !== nameOf(target, id))
    .toSorted((left, right) => left - right);
}

/** Sockets allocated in both states with another jewel, or with a jewel in one only. */
function changedJewels(base: TreeState, target: TreeState): readonly number[] {
  return base.allocated
    .filter((id) => target.allocated.includes(id) && base.jewels[id] !== target.jewels[id])
    .toSorted((left, right) => left - right);
}

function diffTreeState(base: TreeState, target: TreeState): TreeSpecDiff {
  const { added, removed, shared } = nodeChanges(base.allocated, target.allocated);
  return {
    added_masteries: masteryPairs(target.masteries, base.masteries),
    added_nodes: added,
    ascendancy_changed: base.ascendClassName !== target.ascendClassName,
    changed_jewels: changedJewels(base, target),
    changed_masteries: changedMasteries(base.masteries, target.masteries),
    changed_overrides: changedOverrides(base, target),
    class_changed: base.className !== target.className,
    removed_masteries: masteryPairs(base.masteries, target.masteries),
    removed_nodes: removed,
    shared_node_count: shared,
    weapon_set_diffs: weaponSetDiffs(base, target),
  };
}

export { diffTreeState };
export type { TreeState };
