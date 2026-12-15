// Mock passive tree edits of a compared build of the Compare tab.

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { BuildView, ComparedEdit } from "../../types";
import { allocateNodes, toggleNode } from "./index";
import { demoTree } from "../../mock-demo";
import { setMasteryEffect } from "../../mock-stats";

/** The tree edit of a compared build. `undefined` for the edits of other commands. */
function comparedTreeEdit(change: ComparedEdit): ((build: BuildView) => BuildView) | undefined {
  if (change.kind === "toggle_node") {
    return (build) =>
      toggleNode(build, change.node_id, {
        tree: demoTree(build.game),
        weaponSet: change.weapon_set,
      });
  }
  if (change.kind === "allocate_nodes") {
    return (build) =>
      allocateNodes(build, change.node_ids, {
        tree: demoTree(build.game),
        weaponSet: change.weapon_set,
      });
  }
  if (change.kind === "set_mastery_effect") {
    return (build) =>
      setMasteryEffect(
        build,
        { effectId: change.effect_id, nodeId: change.node_id },
        demoTree(build.game),
      );
  }
  return undefined;
}

export { comparedTreeEdit };
