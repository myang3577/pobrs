// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { BuildView, ComparedEdit } from "../../../backend/types";
import type { JSX } from "react";
import { TreeTab } from "../../../tree/TreeTab";
import type { Workbench } from "../../../state/use-workbench";

interface ComparedTreeProps {
  readonly build: BuildView;
  readonly workbench: Workbench;
  readonly onEditCompared: (edit: ComparedEdit) => Promise<boolean>;
}

/** The annotations of an evaluated build. Without them, the jewel rings come from the text. */
function annotationsOf(build: BuildView): BuildView["tree_annotations"] | undefined {
  if (!build.evaluated) {
    return undefined;
  }
  return build.tree_annotations;
}

/** The tree of the compared build, to the right of the tree of the active build. */
function ComparedTree({ build, workbench, onEditCompared }: ComparedTreeProps): JSX.Element {
  return (
    <TreeTab
      tree={workbench.tree}
      assetManifest={workbench.assetManifest}
      assetRevision={workbench.assetRevision}
      className={build.class_name}
      ascendancyName={build.ascend_class_name}
      clusterGraph={build.cluster_graph}
      game={build.game}
      allocated={build.allocated_nodes}
      allocationCounts={build.allocation_counts}
      masteryEffects={build.mastery_effects}
      nodeOverrides={build.node_overrides}
      weaponSetNodes={build.weapon_set_nodes}
      weaponSetCount={build.weapon_set_count}
      jewelSockets={build.jewel_sockets}
      jewelItems={build.jewel_items}
      treeAnnotations={annotationsOf(build)}
      hasBuild
      searchOnlyToolbar
      onToggleNode={async (nodeId, weaponSet) =>
        onEditCompared({ kind: "toggle_node", node_id: nodeId, weapon_set: weaponSet })
      }
      onAllocatePath={async (nodeIds, weaponSet) =>
        onEditCompared({ kind: "allocate_nodes", node_ids: nodeIds, weapon_set: weaponSet })
      }
      onSetMasteryEffect={(nodeId, effectId) => {
        void onEditCompared({
          effect_id: effectId,
          kind: "set_mastery_effect",
          node_id: nodeId,
        });
      }}
    />
  );
}

export { ComparedTree };
