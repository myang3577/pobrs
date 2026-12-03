// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JewelItemView, TreeGraphView, TreeJewelSocketView } from "../backend/types";
import type { JSX } from "react";
import { JewelSockets } from "./JewelSockets";
import { SetSelector } from "../tabs/SetSelector";
import type { SetSelectorProps } from "../tabs/SetSelector";
import { TreeCanvas } from "./TreeCanvas";
import type { TreeCanvasProps } from "./TreeCanvas";
import { socketRadii } from "./draw/jewel-radius";
import { useMemo } from "react";

const NO_SOCKETS: readonly TreeJewelSocketView[] = [];
const NO_JEWELS: readonly JewelItemView[] = [];

interface TreeTabProps extends Omit<TreeCanvasProps, "tree"> {
  readonly tree: TreeGraphView | undefined;
  /** Allocated jewel sockets of the active spec. */
  readonly jewelSockets?: readonly TreeJewelSocketView[] | undefined;
  readonly jewelItems?: readonly JewelItemView[] | undefined;
  readonly onSetTreeJewel?: ((nodeId: number, itemId: number | null) => void) | undefined;
  /** Tree spec selector above the tree. Hidden when omitted. */
  readonly specs?: Omit<SetSelectorProps, "label" | "onSelect"> & {
    readonly handleSelect: SetSelectorProps["onSelect"];
  };
}

/** Interactive passive tree. A click allocates the path to a node, or unallocates a node. */
function TreeTab({
  tree,
  specs,
  jewelSockets = NO_SOCKETS,
  jewelItems = NO_JEWELS,
  onSetTreeJewel,
  allocated,
  allocationCounts,
  masteryEffects,
  weaponSet1Nodes,
  weaponSet2Nodes,
  hasBuild,
  buildGeneration,
  buildRevision,
  onToggleNode,
  onAllocatePath,
  onSetMasteryEffect,
  onPreviewNode,
  onPreviewPath,
}: TreeTabProps): JSX.Element {
  const jewelRadii = useMemo(
    () => socketRadii(jewelSockets, jewelItems),
    [jewelSockets, jewelItems],
  );
  return (
    <section aria-label="Tree" className="tab-panel">
      {specs !== undefined && (
        <SetSelector
          label="Tree Spec"
          sets={specs.sets}
          active={specs.active}
          onSelect={specs.handleSelect}
        />
      )}
      {hasBuild && onSetTreeJewel !== undefined && (
        <JewelSockets sockets={jewelSockets} items={jewelItems} onSetJewel={onSetTreeJewel} />
      )}
      {tree === undefined && (
        <p className="muted">
          Load game data for the active game (Import tab) to view its passive tree.
        </p>
      )}
      {tree !== undefined && (
        <TreeCanvas
          key={`${tree.version}:${tree.nodes.length}`}
          tree={tree}
          allocated={allocated}
          allocationCounts={allocationCounts}
          masteryEffects={masteryEffects}
          jewelRadii={jewelRadii}
          weaponSet1Nodes={weaponSet1Nodes}
          weaponSet2Nodes={weaponSet2Nodes}
          hasBuild={hasBuild}
          buildGeneration={buildGeneration}
          buildRevision={buildRevision}
          onToggleNode={onToggleNode}
          onAllocatePath={onAllocatePath}
          onSetMasteryEffect={onSetMasteryEffect}
          onPreviewNode={onPreviewNode}
          onPreviewPath={onPreviewPath}
        />
      )}
    </section>
  );
}

export { TreeTab };
