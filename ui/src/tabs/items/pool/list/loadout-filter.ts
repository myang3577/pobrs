// The loadout filter of the item list (upstream `ItemListClass:UpdateLoadoutList` and
// `UpdateList`): the items of the current loadout, or of a loadout or set by its name.

import type { BuildItemView, NamedSetSummary } from "../../../../backend/types";
import type { SetNames } from "./set-names";

const ANY_LOADOUT = "Any Loadout";
const CURRENT_LOADOUT = "Current Loadout";
const ONE_SET = 1;

/** The filter choices: any and the current loadout, then the loadouts and item sets by name. */
function loadoutOptions(sets: SetNames): readonly string[] {
  const names = [
    ...sets.loadouts.map((loadout) => loadout.name),
    ...sets.item_sets.map((set) => set.title),
  ];
  return [...new Set([ANY_LOADOUT, CURRENT_LOADOUT, ...names])];
}

/** `choice`, or any loadout when the build has no loadout or set of that name. */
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

/** Whether the item set or the tree jewel sockets of the loadout `choice` hold `item`. */
function inLoadout(item: BuildItemView, sets: SetNames, choice: string): boolean {
  if (choice === ANY_LOADOUT) {
    return true;
  }
  const { itemSet, spec } = loadoutSets(sets, choice);
  return (
    (itemSet !== undefined && item.used_in_sets.includes(itemSet)) ||
    (spec !== undefined && (item.used_in_specs ?? []).includes(spec))
  );
}

export { ANY_LOADOUT, inLoadout, loadoutOptions, shownLoadout };
