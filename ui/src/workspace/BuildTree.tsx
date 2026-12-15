import type { BuildView } from "../backend/types";
import type { JSX } from "react";
import { TreeTab } from "../tree/TreeTab";
import type { TreeTabProps } from "../tree/TreeTab";
import type { Workbench } from "../state/use-workbench";

type BuildTreeWorkbench = Pick<Workbench, "assetManifest" | "assetRevision" | "tree">;

interface BuildTreeProps extends Partial<
  Pick<TreeTabProps, "onAllocatePath" | "onSetMasteryEffect" | "onToggleNode">
> {
  readonly build: BuildView;
  readonly workbench: BuildTreeWorkbench;
}

/** The annotations of an evaluated build. Without them, the jewel rings come from the text. */
function annotationsOf(build: BuildView): BuildView["tree_annotations"] | undefined {
  if (!build.evaluated) {
    return undefined;
  }
  return build.tree_annotations;
}

function ignoreToggle(): void {
  // Without edit handlers, the tree only shows the allocation.
}

/**
 * The passive tree of `build`, which is not the active build, with only the Search footer.
 * Without edit handlers, it is read-only.
 */
function BuildTree({
  build,
  workbench,
  onAllocatePath,
  onSetMasteryEffect,
  onToggleNode = ignoreToggle,
}: BuildTreeProps): JSX.Element {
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
      onToggleNode={onToggleNode}
      onAllocatePath={onAllocatePath}
      onSetMasteryEffect={onSetMasteryEffect}
    />
  );
}

export { BuildTree };
export type { BuildTreeWorkbench };
