import type { BuildView } from "../../../../backend/types";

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

export { NO_SETS };
export type { SetNames };
