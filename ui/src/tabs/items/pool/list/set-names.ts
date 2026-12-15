import type { BuildView, NamedSetSummary } from "../../../../backend/types";

/** The item sets, tree specs, and loadouts of a build. */
type SetNames = Pick<
  BuildView,
  "active_item_set" | "active_spec" | "item_sets" | "loadouts" | "tree_specs"
>;

const NO_SETS: SetNames = {
  active_item_set: 0,
  active_spec: 0,
  item_sets: [],
  loadouts: [],
  tree_specs: [],
};

/** The names of the sets with the IDs `ids`. */
function namesOf(sets: readonly NamedSetSummary[], ids: readonly number[]): string {
  return sets
    .filter((set) => ids.includes(set.id))
    .map((set) => set.title)
    .join(", ");
}

export { NO_SETS, namesOf };
export type { SetNames };
