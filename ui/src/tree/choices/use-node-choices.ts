// Props, DOM nodes, and events are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { TreeGraphView, TreeNodeView } from "../../backend/types";
import type { NodeChoices } from "./tree-choice-edits";
import { selectAscendancyOf } from "./ascendancy-click";
import { useAttributeChoice } from "./attributes/use-attribute-choice";
import { useMasterySelection } from "../overlay/use-mastery-selection";
import { useTattooChoice } from "./use-tattoo-choice";

const NO_TATTOO_GROUPS: NonNullable<TreeGraphView["tattoo_groups"]> = [];

interface NodeChoiceOptions {
  readonly allocated: readonly number[];
  readonly allocatedSet: ReadonlySet<number>;
  readonly buildGeneration: number | undefined;
  readonly choices: NodeChoices | undefined;
  readonly hasBuild: boolean;
  readonly tree: TreeGraphView;
  /** Allocates the path to a node, or unallocates the node. */
  readonly onNodeClick: (nodeId: number) => unknown;
  /** Unallocates a mastery. */
  readonly onUnallocate: (nodeId: number) => unknown;
  readonly pathTo: (nodeId: number) => readonly number[] | undefined;
}

interface NodeChoiceState {
  readonly attribute: ReturnType<typeof useAttributeChoice>;
  readonly mastery: ReturnType<typeof useMasterySelection>;
  readonly tattoo: ReturnType<typeof useTattooChoice>;
  readonly handleClose: () => void;
  readonly handleNodeClick: (nodeId: number) => void;
  /** Returns whether it handled the right click. */
  readonly handleNodeContextMenu: (node: TreeNodeView) => boolean;
}

/** The choices on passive nodes: masteries, attributes, tattoos, and ascendancies. */
function useNodeChoices(options: NodeChoiceOptions): NodeChoiceState {
  const { allocated, allocatedSet, buildGeneration, choices, hasBuild, pathTo, tree } = options;
  const attribute = useAttributeChoice({
    allocated: allocatedSet,
    buildGeneration,
    choices: choices?.attributes,
    nodes: tree.nodes,
    onNodeClick: options.onNodeClick,
    pathTo,
  });
  const mastery = useMasterySelection({
    allocated,
    buildGeneration,
    hasBuild,
    onPathNodeClick: attribute.handleNodeClick,
    onToggleNode: options.onUnallocate,
    pathTo,
    tree,
  });
  const tattoo = useTattooChoice({
    allocated: allocatedSet,
    buildGeneration,
    choices: choices?.tattoos,
    groups: tree.tattoo_groups ?? NO_TATTOO_GROUPS,
    nodes: tree.nodes,
    onOpenMastery: mastery.handleCanvasNodeClick,
  });
  return {
    attribute,
    handleClose: () => {
      attribute.handleClose();
      mastery.handleCloseMastery();
      tattoo.handleClose();
    },
    handleNodeClick: (nodeId) => {
      tattoo.handleClose();
      const node = tree.nodes.find((entry) => entry.id === nodeId);
      const classes = choices?.classes;
      if (
        classes !== undefined &&
        node !== undefined &&
        !allocatedSet.has(nodeId) &&
        selectAscendancyOf(node, tree, classes)
      ) {
        return;
      }
      mastery.handleCanvasNodeClick(nodeId);
    },
    handleNodeContextMenu: (node) =>
      attribute.handleNodeContextMenu(node) || tattoo.handleNodeContextMenu(node),
    mastery,
    tattoo,
  };
}

export { useNodeChoices };
