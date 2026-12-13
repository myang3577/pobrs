import type { BuildView } from "../backend/types";
import type { JSX } from "react";
import { TreeTab } from "../tree/TreeTab";
import type { Workbench } from "../state/use-workbench";

type ReadOnlyTreeWorkbench = Pick<Workbench, "assetManifest" | "assetRevision" | "tree">;

interface ReadOnlyTreeProps {
  readonly build: BuildView;
  readonly workbench: ReadOnlyTreeWorkbench;
}

/** Annotations of an evaluated build. Without them, jewel rings fall back to item text. */
function annotationsOf(build: BuildView): BuildView["tree_annotations"] | undefined {
  if (!build.evaluated) {
    return undefined;
  }
  return build.tree_annotations;
}

function ignoreToggle(): void {
  // Read-only trees display allocation without mutating the build.
}

/** Read-only passive tree showing a build's active allocation without edit actions. */
function ReadOnlyTree({ build, workbench }: ReadOnlyTreeProps): JSX.Element {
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
      onToggleNode={ignoreToggle}
    />
  );
}

export { ReadOnlyTree };
export type { ReadOnlyTreeWorkbench };
