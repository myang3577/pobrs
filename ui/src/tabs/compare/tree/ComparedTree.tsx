import type { BuildView } from "../../../backend/types";
import type { JSX } from "react";
import { TreeTab } from "../../../tree/TreeTab";
import type { Workbench } from "../../../state/use-workbench";

interface ComparedTreeProps {
  readonly build: BuildView;
  readonly workbench: Workbench;
}

/** The annotations of an evaluated build. Without them, the jewel rings come from the text. */
function annotationsOf(build: BuildView): BuildView["tree_annotations"] | undefined {
  if (!build.evaluated) {
    return undefined;
  }
  return build.tree_annotations;
}

function ignoreToggle(): void {
  // The tree of a compared build only shows its allocation.
}

/** The tree of the compared build, to the right of the tree of the active build. */
function ComparedTree({ build, workbench }: ComparedTreeProps): JSX.Element {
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
      weaponSet1Nodes={build.weapon_set1_nodes}
      weaponSet2Nodes={build.weapon_set2_nodes}
      jewelSockets={build.jewel_sockets}
      jewelItems={build.jewel_items}
      treeAnnotations={annotationsOf(build)}
      hasBuild
      onToggleNode={ignoreToggle}
    />
  );
}

export { ComparedTree };
