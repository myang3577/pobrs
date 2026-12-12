// The tree diff that the overlay of a compared build draws on the tree of the active build.
// It follows `GetCompareNodeColor` of upstream `PassiveTreeView.lua`.

import type { BuildDiff, TreeSpecDiff } from "../../../backend/types";

/**
 * Added nodes are allocated by the compared build only, removed nodes by the active build only.
 * Masteries and jewels that differ show as changed. Upstream does not mark weapon sets and
 * tattoos, so the diff leaves them out.
 */
function compareTreeDiff(diff: BuildDiff): TreeSpecDiff {
  return { ...diff.tree, changed_overrides: [], weapon_set_diffs: [] };
}

export { compareTreeDiff };
