// The loadout filter of the item list (upstream `ItemListClass:UpdateLoadoutList` and
// `UpdateList`): Any Loadout, Current Loadout, Unused Items, then loadouts and item sets by name.

// ReadonlySet is a built-in read-only collection; oxlint's parameter rule still flags it.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildItemView, NamedSetSummary } from "../../../../backend/types";
import type { SetNames } from "./set-names";
import { isItemInUse } from "../pool-slot";

const ANY_LOADOUT = "Any Loadout";
const CURRENT_LOADOUT = "Current Loadout";
const UNUSED_ITEMS = "Unused Items";
const ONE_SET = 1;

/** The filter choices: Any Loadout, Current Loadout, Unused Items, then loadouts and item sets. */
function loadoutOptions(sets: SetNames): readonly string[] {
  const names = [
    ...sets.loadouts.map((loadout) => loadout.name),
    ...sets.item_sets.map((set) => set.title),
  ];
  return [...new Set([ANY_LOADOUT, CURRENT_LOADOUT, UNUSED_ITEMS, ...names])];
}

/** `choice`, or Any Loadout when the build has no loadout or set of that name. */
function shownLoadout(sets: SetNames, choice: string): string {
  if (loadoutOptions(sets).includes(choice)) {
    return choice;
  }
  return ANY_LOADOUT;
}

/** The only set of `list`, as upstream takes it for a name that no set has. */
function onlySet(list: readonly NamedSetSummary[]): number | undefined {
  const [only] = list;
  if (list.length === ONE_SET) {
    return only?.id;
  }
  return undefined;
}

/** The item set and the tree spec of the loadout `choice`. */
function loadoutSets(
  sets: SetNames,
  choice: string,
): { readonly itemSet: number | undefined; readonly spec: number | undefined } {
  if (choice === CURRENT_LOADOUT) {
    return { itemSet: sets.active_item_set, spec: sets.active_spec };
  }
  const loadout = sets.loadouts.find((entry) => entry.name === choice);
  return {
    itemSet:
      sets.item_sets.find((set) => set.title === choice)?.id ??
      onlySet(sets.item_sets) ??
      loadout?.item_set,
    spec:
      sets.tree_specs.find((spec) => spec.title === choice)?.id ??
      onlySet(sets.tree_specs) ??
      loadout?.tree_spec,
  };
}

interface LoadoutFilterContext {
  readonly sets: SetNames;
  readonly choice: string;
  readonly socketedIds: ReadonlySet<number>;
}

/** Whether `item` matches the selected loadout filter (`ItemListControl.lua:128-192`). */
function inLoadout(item: BuildItemView, ctx: LoadoutFilterContext): boolean {
  if (ctx.choice === ANY_LOADOUT) {
    return true;
  }
  if (ctx.choice === UNUSED_ITEMS) {
    return !isItemInUse(item, ctx.socketedIds);
  }
  const { itemSet, spec } = loadoutSets(ctx.sets, ctx.choice);
  return (
    (itemSet !== undefined && item.used_in_sets.includes(itemSet)) ||
    (spec !== undefined &&
      ((item.used_in_specs ?? []).includes(spec) ||
        (spec === ctx.sets.active_spec && ctx.socketedIds.has(item.id))))
  );
}

export { ANY_LOADOUT, inLoadout, loadoutOptions, shownLoadout };
