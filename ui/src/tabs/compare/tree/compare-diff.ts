// The tree diff that the overlay draws, following `GetCompareNodeColor` in `PassiveTreeView.lua`
// (PoE 1 marks mastery overrides blue; PoE 2 marks weapon-set differences blue).

import type { BuildDiff, Game, TreeGraphView, TreeSpecDiff } from "../../../backend/types";

function masteryOverrides(
  changedOverrides: readonly number[],
  tree: TreeGraphView | undefined,
): readonly number[] {
  if (tree === undefined) {
    return changedOverrides;
  }
  const masteryIds = new Set(
    tree.nodes.filter((node) => node.kind === "mastery").map((node) => node.id),
  );
  return changedOverrides.filter((id) => masteryIds.has(id));
}

/**
 * Added nodes are allocated by the compared build only, removed nodes by the active build only.
 * Masteries and jewels that differ show as changed; PoE 1 also marks mastery overrides and PoE 2
 * marks weapon-set differences.
 */
function compareTreeDiff(diff: BuildDiff, game: Game, tree?: TreeGraphView): TreeSpecDiff {
  if (game === "poe2") {
    return {
      ...diff.tree,
      changed_overrides: [],
      weapon_set_diffs: diff.tree.weapon_set_diffs,
    };
  }
  return {
    ...diff.tree,
    changed_overrides: masteryOverrides(diff.tree.changed_overrides, tree),
    weapon_set_diffs: [],
  };
}

export { compareTreeDiff };
