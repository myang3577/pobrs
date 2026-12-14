// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { IpcClient, TreeGraphView, TreeSpecDiff } from "../backend/types";
import type { TreeScene, TreeSceneInput } from "./draw/scene/use-tree-scene";
import type { JSX } from "react";
import { TreeArtContext } from "../assets/tree-sprites/tree-art";
import type { TreeBarControlsProps } from "./overlay/tools/tree-bar-controls";
import { TreeCanvas } from "./TreeCanvas";
import type { TreeCanvasProps } from "./use-tree-interaction";
import { treeBarControls } from "./overlay/tools/tree-bar-controls";
import { useTreeScene } from "./draw/scene/use-tree-scene";
import { useTreeSpecs } from "./toolbar/specs/use-tree-specs";

interface TreeTabProps
  extends
    Omit<
      TreeCanvasProps,
      | "annotations"
      | "clusterSockets"
      | "jewelRadii"
      | "onManageSpecs"
      | "onStepSpec"
      | "specCompare"
      | "tree"
    >,
    Omit<TreeBarControlsProps, "specCompare" | "specManager">,
    TreeSceneInput {
  readonly tree: TreeGraphView | undefined;
  /** What a compared build of the Compare tab changes. It replaces the spec compare. */
  readonly compareDiff?: TreeSpecDiff | undefined;
  /** Lists the rows of the tree spec manager. */
  readonly listTreeSpecRows?: IpcClient["listTreeSpecRows"] | undefined;
}

interface TreeTabView extends TreeScene {
  readonly specs: ReturnType<typeof useTreeSpecs>;
}

function useTreeTabView(props: TreeTabProps): TreeTabView {
  const scene = useTreeScene(props);
  const specs = useTreeSpecs(props);
  return { ...scene, specs };
}

/**
 * Interactive passive tree. It fills the tab above one bar of controls, like upstream
 * `TreeTab.lua`. A click allocates the path to a node, or unallocates a node.
 */
function TreeTab(props: TreeTabProps): JSX.Element {
  const { game, hasBuild, onSetTreeJewel, tree } = props;
  const view = useTreeTabView(props);
  const controls = treeBarControls({
    ...props,
    specCompare: view.specs.compare,
    specManager: view.specs.manager,
  });
  if (tree === undefined || view.mergedTree === undefined) {
    return (
      <section aria-label="Tree" className="tab-panel tree-panel">
        <div className="tree-tab">
          <p className="muted tree-stage tree-empty">
            Load game data for the active game (Import/Export tab) to view its passive tree.
          </p>
          <div className="tree-toolbar">
            {controls.specs}
            {controls.finder}
          </div>
        </div>
      </section>
    );
  }
  return (
    <section aria-label="Tree" className="tab-panel tree-panel">
      <TreeArtContext value={view.art}>
        <TreeCanvas
          key={`${tree.version}:${tree.nodes.length}`}
          tree={view.mergedTree}
          allocated={props.allocated}
          allocationCounts={props.allocationCounts}
          masteryEffects={props.masteryEffects}
          game={game}
          jewelSockets={view.jewelSockets}
          jewelItems={view.jewelItems}
          comparedJewels={props.comparedJewels}
          jewelRadii={view.jewelRadii}
          clusterSockets={view.clusterSockets}
          annotations={view.annotations}
          weaponSetNodes={props.weaponSetNodes}
          weaponSetCount={props.weaponSetCount}
          allocMode={props.allocMode}
          onAllocMode={props.onAllocMode}
          hasBuild={hasBuild}
          buildGeneration={props.buildGeneration}
          savedView={props.savedView}
          buildRevision={props.buildRevision}
          onToggleNode={props.onToggleNode}
          onAllocatePath={props.onAllocatePath}
          onSetMasteryEffect={props.onSetMasteryEffect}
          previewMasteryEffect={props.previewMasteryEffect}
          onSetTreeJewel={onSetTreeJewel}
          onPreviewNode={props.onPreviewNode}
          onPreviewPath={props.onPreviewPath}
          previewNodeAlone={props.previewNodeAlone}
          computeNodePower={props.computeNodePower}
          specCompare={view.specs.compare.overlay}
          nodeChoices={props.nodeChoices}
          barControls={controls}
          onManageSpecs={view.specs.manager.handleOpen}
          onStepSpec={view.specs.manager.handleStep}
        />
      </TreeArtContext>
    </section>
  );
}

export { TreeTab };
export type { TreeTabProps };
