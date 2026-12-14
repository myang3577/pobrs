// Props, DOM nodes, and events are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { AllocMode, TreeGraphView, TreeNodeView } from "../../backend/types";
import type { NodeChoices } from "./tree-choice-edits";
import { selectClassOf } from "./class-click";
import { useAttributeChoice } from "./attributes/use-attribute-choice";
import { useMasterySelection } from "../overlay/use-mastery-selection";
import { useNodeNote } from "./notes/use-node-note";
import { useTattooChoice } from "./tattoos/use-tattoo-choice";
import { useVariantChoice } from "./variants/use-variant-choice";

const NO_TATTOO_GROUPS: NonNullable<TreeGraphView["tattoo_groups"]> = [];

interface NodeChoiceOptions {
  /** The allocation mode of the tool bar. */
  readonly allocMode: AllocMode;
  readonly allocated: readonly number[];
  readonly allocatedSet: ReadonlySet<number>;
  readonly buildGeneration: number | undefined;
  readonly choices: NodeChoices | undefined;
  readonly hasBuild: boolean;
  readonly tree: TreeGraphView;
  /** Allocates the path to a node in an allocation mode, or unallocates the node. */
  readonly onNodeClick: (nodeId: number, mode: AllocMode) => unknown;
  /** Allocates the nodes of a path in an allocation mode. */
  readonly onAllocatePath?: ((nodeIds: readonly number[], mode: AllocMode) => unknown) | undefined;
  /** Sets the effect of an allocated mastery. */
  readonly onSetMasteryEffect: ((nodeId: number, effectId: number) => void) | undefined;
  /** The path to a node in the allocation mode of the tool bar. */
  readonly pathTo: (nodeId: number) => readonly number[] | undefined;
  readonly pathIn: (nodeId: number, mode: AllocMode) => readonly number[] | undefined;
}

interface NodeChoiceState {
  readonly attribute: ReturnType<typeof useAttributeChoice>;
  readonly mastery: ReturnType<typeof useMasterySelection>;
  readonly tattoo: ReturnType<typeof useTattooChoice>;
  readonly note: ReturnType<typeof useNodeNote>;
  readonly variant: ReturnType<typeof useVariantChoice>;
  readonly handleClose: () => void;
  /**
   * A left click in an allocation mode: the tool bar mode, or a weapon set for one Ctrl+Shift
   * click (`PassiveTreeView.lua` `clickAllocMode`).
   */
  readonly handleNodeClick: (nodeId: number, mode: AllocMode) => void;
  /** Returns whether it handled the right click. Shift+right-click edits the note. */
  readonly handleNodeContextMenu: (node: TreeNodeView, shift: boolean) => boolean;
}

/**
 * The choices on passive nodes: masteries, attributes, variants, tattoos, classes, and
 * ascendancies.
 */
function useNodeChoices(options: NodeChoiceOptions): NodeChoiceState {
  const { allocMode, allocated, allocatedSet, buildGeneration, choices, hasBuild, pathTo, tree } =
    options;
  const attribute = useAttributeChoice({
    allocMode,
    allocated: allocatedSet,
    attributeOptions: tree.attribute_options,
    buildGeneration,
    choices: choices?.attributes,
    nodes: tree.nodes,
    onAllocatePath: options.onAllocatePath,
    onNodeClick: options.onNodeClick,
    pathIn: options.pathIn,
  });
  const mastery = useMasterySelection({
    allocated,
    buildGeneration,
    hasBuild,
    onPathNodeClick: (nodeId) => attribute.handleNodeClick(nodeId, allocMode),
    onSetEffect: options.onSetMasteryEffect,
    pathTo,
    tree,
  });
  const tattoo = useTattooChoice({
    allocated: allocatedSet,
    buildGeneration,
    choices: choices?.tattoos,
    groups: tree.tattoo_groups ?? NO_TATTOO_GROUPS,
    nodes: tree.nodes,
    onOpenMastery: mastery.handleOpenMastery,
  });
  const variant = useVariantChoice({
    allocated: allocatedSet,
    buildGeneration,
    choices: choices?.variants,
    nodes: tree.nodes,
    pathIn: options.pathIn,
  });
  const note = useNodeNote(choices?.notes);
  return {
    attribute,
    handleClose: () => {
      attribute.handleClose();
      mastery.handleCloseMastery();
      tattoo.handleClose();
      variant.handleClose();
      note.handleClose();
    },
    handleNodeClick: (nodeId, mode) => {
      tattoo.handleClose();
      const node = tree.nodes.find((entry) => entry.id === nodeId);
      const classes = choices?.classes;
      if (
        classes !== undefined &&
        node !== undefined &&
        !allocatedSet.has(nodeId) &&
        selectClassOf(node, tree, classes)
      ) {
        return;
      }
      // Only `PoE` 1 has masteries, and only `PoE` 2 has weapon sets.
      if (node?.kind === "mastery") {
        mastery.handleCanvasNodeClick(nodeId);
      } else if (!variant.handleNodeClick(nodeId, mode)) {
        attribute.handleNodeClick(nodeId, mode);
      }
    },
    handleNodeContextMenu: (node, shift) => {
      if (shift) {
        return note.handleOpen(node);
      }
      return (
        attribute.handleNodeContextMenu(node) ||
        variant.handleNodeContextMenu(node) ||
        tattoo.handleNodeContextMenu(node)
      );
    },
    mastery,
    note,
    tattoo,
    variant,
  };
}

export { useNodeChoices };
