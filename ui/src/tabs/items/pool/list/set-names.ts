import type { BuildView } from "../../../../backend/types";

/** The item sets and tree specs of a build. */
type SetNames = Pick<BuildView, "item_sets" | "tree_specs">;

const NO_SETS: SetNames = { item_sets: [], tree_specs: [] };

/** The names of the sets with the IDs `ids`. */
function namesOf(sets: SetNames["item_sets"], ids: readonly number[]): string {
  return sets
    .filter((set) => ids.includes(set.id))
    .map((set) => set.title)
    .join(", ");
}

export { NO_SETS, namesOf };
export type { SetNames };
