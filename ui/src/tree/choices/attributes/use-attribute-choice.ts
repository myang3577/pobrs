// Props, DOM nodes, and events are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Short ternaries keep the click rules flat.
/* oxlint-disable eslint/no-ternary */

import type {
  AllocMode,
  AttributeOptionView,
  PassiveAttribute,
  TreeNodeView,
} from "../../../backend/types";
import { nextAttribute, unlockedAttributes } from "./attribute-labels";
import { useCallback, useMemo, useState } from "react";
import { useHeldAttribute } from "./attribute-keys";

/** The attribute choices of the build and the edits that change them. */
interface AttributeChoices {
  /** The attribute that newly allocated attribute nodes give. */
  readonly pathAttribute: PassiveAttribute;
  readonly onPathAttribute: (attribute: PassiveAttribute) => void;
  readonly onNodeAttribute: (nodeId: number, attribute: PassiveAttribute) => void;
}

interface AttributeChoiceOptions {
  /** The allocation mode of the tool bar, which right clicks use. */
  readonly allocMode: AllocMode;
  readonly allocated: ReadonlySet<number>;
  /** The options of the attribute nodes of the tree. */
  readonly attributeOptions: readonly AttributeOptionView[] | undefined;
  readonly buildGeneration: number | undefined;
  /** `undefined` when the build has no attribute nodes. */
  readonly choices: AttributeChoices | undefined;
  readonly nodes: readonly TreeNodeView[];
  /** Allocates the path to a node in an allocation mode, or unallocates the node. */
  readonly onNodeClick: (nodeId: number, mode: AllocMode) => unknown;
  /** Allocates the nodes of a path in an allocation mode. */
  readonly onAllocatePath: ((nodeIds: readonly number[], mode: AllocMode) => unknown) | undefined;
  readonly pathIn: (nodeId: number, mode: AllocMode) => readonly number[] | undefined;
}

interface AttributeChoiceController {
  /** The unallocated attribute node whose picker is open. */
  readonly target: TreeNodeView | undefined;
  /** The options that the build can choose, in upstream order. */
  readonly unlocked: readonly PassiveAttribute[];
  readonly handleChoose: (attribute: PassiveAttribute) => void;
  readonly handleClose: () => void;
  /** A left click in an allocation mode: the tool bar mode, or a weapon set for Ctrl+Shift. */
  readonly handleNodeClick: (nodeId: number, mode: AllocMode) => unknown;
  /** Returns whether it handled the right click. */
  readonly handleNodeContextMenu: (node: TreeNodeView) => boolean;
}

interface PickerState {
  readonly buildGeneration: number | undefined;
  readonly nodeId: number;
  /** The allocation mode of the click that opened the picker (`ModifyAttributePopup`). */
  readonly mode: AllocMode;
  /** The path to the node when the picker opened, which can be the trace that ends at it. */
  readonly path: readonly number[] | undefined;
}

/** The attribute node whose picker is open, while the user can still allocate it. */
function pickerTarget(
  picker: PickerState | undefined,
  nodeById: ReadonlyMap<number, TreeNodeView>,
  options: AttributeChoiceOptions,
): TreeNodeView | undefined {
  if (
    picker === undefined ||
    options.choices === undefined ||
    picker.buildGeneration !== options.buildGeneration ||
    options.allocated.has(picker.nodeId)
  ) {
    return undefined;
  }
  return nodeById.get(picker.nodeId);
}

/** What a click on a node does. */
type ClickAction =
  | { readonly kind: "allocate"; readonly attribute: PassiveAttribute }
  | { readonly kind: "ask" }
  | { readonly kind: "click" }
  | { readonly kind: "switch"; readonly attribute: PassiveAttribute };

interface ClickInput {
  readonly allocated: boolean;
  readonly attributeNode: boolean;
  readonly held: PassiveAttribute | undefined;
}

const PLAIN_CLICK: ClickAction = { kind: "click" };

/**
 * A held attribute key switches an allocated attribute node, or sets the attribute of each
 * attribute node of a new path. Without a key, a new attribute node asks for the attribute.
 */
function leftClickAction({ allocated, attributeNode, held }: ClickInput): ClickAction {
  if (held === undefined) {
    return attributeNode && !allocated ? { kind: "ask" } : PLAIN_CLICK;
  }
  if (!allocated) {
    return { attribute: held, kind: "allocate" };
  }
  return attributeNode ? { attribute: held, kind: "switch" } : PLAIN_CLICK;
}

/**
 * Allocates the node of the picker with the attribute that the user chose, along the path that
 * the click that opened the picker had.
 */
function allocatePicked(
  picker: PickerState,
  attribute: PassiveAttribute,
  context: {
    readonly options: AttributeChoiceOptions;
    readonly run: (nodeId: number, action: ClickAction, mode: AllocMode) => unknown;
  },
): void {
  const { onAllocatePath, choices } = context.options;
  if (picker.path === undefined || onAllocatePath === undefined) {
    context.run(picker.nodeId, { attribute, kind: "allocate" }, picker.mode);
    return;
  }
  choices?.onPathAttribute(attribute);
  onAllocatePath(picker.path, picker.mode);
}

/** Runs the actions that do not open the picker. */
function useClickRunner(
  options: AttributeChoiceOptions,
): (nodeId: number, action: ClickAction, mode: AllocMode) => unknown {
  const { choices, onNodeClick } = options;
  return useCallback(
    (nodeId, action, mode) => {
      if (action.kind === "switch") {
        return choices?.onNodeAttribute(nodeId, action.attribute);
      }
      if (action.kind === "allocate") {
        choices?.onPathAttribute(action.attribute);
      }
      return onNodeClick(nodeId, mode);
    },
    [choices, onNodeClick],
  );
}

/**
 * The clicks on `PoE` 2 attribute nodes, as in upstream `PassiveTreeView.lua`. A right click
 * switches an allocated node to the next attribute, or allocates the node with the last one.
 */
function useAttributeChoice(options: AttributeChoiceOptions): AttributeChoiceController {
  const { allocMode, allocated, attributeOptions, buildGeneration, choices, nodes, pathIn } =
    options;
  const unlocked = useMemo(
    () => unlockedAttributes(attributeOptions, allocated),
    [attributeOptions, allocated],
  );
  const heldAttribute = useHeldAttribute(choices !== undefined);
  const nodeById = useMemo(() => new Map(nodes.map((node) => [node.id, node])), [nodes]);
  const [picker, setPicker] = useState<PickerState>();
  const target = pickerTarget(picker, nodeById, options);
  const run = useClickRunner(options);

  const handleNodeClick = useCallback(
    (nodeId: number, mode: AllocMode): unknown => {
      const reachable = choices !== undefined && pathIn(nodeId, mode) !== undefined;
      const action = leftClickAction({
        allocated: allocated.has(nodeId),
        attributeNode: reachable && nodeById.get(nodeId)?.choice?.kind === "attribute",
        held: reachable ? heldAttribute() : undefined,
      });
      if (action.kind === "ask") {
        setPicker({ buildGeneration, mode, nodeId, path: pathIn(nodeId, mode) });
        return false;
      }
      setPicker(undefined);
      return run(nodeId, action, mode);
    },
    [allocated, buildGeneration, choices, heldAttribute, nodeById, pathIn, run],
  );

  const handleNodeContextMenu = useCallback(
    (node: TreeNodeView): boolean => {
      if (choices === undefined || node.choice?.kind !== "attribute") {
        return false;
      }
      setPicker(undefined);
      const attribute =
        heldAttribute() ?? nextAttribute(unlocked, node.name) ?? choices.pathAttribute;
      if (allocated.has(node.id)) {
        run(node.id, { attribute, kind: "switch" }, allocMode);
      } else if (pathIn(node.id, allocMode) !== undefined) {
        run(node.id, { attribute, kind: "allocate" }, allocMode);
      }
      return true;
    },
    [allocMode, allocated, choices, heldAttribute, pathIn, run, unlocked],
  );

  return {
    handleChoose: (attribute) => {
      setPicker(undefined);
      if (picker !== undefined && target !== undefined) {
        allocatePicked(picker, attribute, { options, run });
      }
    },
    handleClose: useCallback(() => {
      setPicker(undefined);
    }, []),
    handleNodeClick,
    handleNodeContextMenu,
    target,
    unlocked,
  };
}

export { useAttributeChoice };
export type { AttributeChoices };
