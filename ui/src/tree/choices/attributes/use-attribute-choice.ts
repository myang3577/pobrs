// Props, DOM nodes, and events are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Short ternaries keep the click rules flat.
/* oxlint-disable eslint/no-ternary */

import type { PassiveAttribute, TreeNodeView } from "../../../backend/types";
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
  readonly allocated: ReadonlySet<number>;
  readonly buildGeneration: number | undefined;
  /** `undefined` when the build has no attribute nodes. */
  readonly choices: AttributeChoices | undefined;
  readonly nodes: readonly TreeNodeView[];
  /** Allocates the path to a node, or unallocates the node. */
  readonly onNodeClick: (nodeId: number) => unknown;
  readonly pathTo: (nodeId: number) => readonly number[] | undefined;
}

interface AttributeChoiceController {
  /** The unallocated attribute node whose picker is open. */
  readonly target: TreeNodeView | undefined;
  readonly handleChoose: (attribute: PassiveAttribute) => void;
  readonly handleClose: () => void;
  readonly handleNodeClick: (nodeId: number) => unknown;
  /** Returns whether it handled the right click. */
  readonly handleNodeContextMenu: (node: TreeNodeView) => boolean;
}

interface PickerState {
  readonly buildGeneration: number | undefined;
  readonly nodeId: number;
}

/** The attribute after the one that a node gives now, by the name of the node. */
const NEXT_ATTRIBUTE: Readonly<Record<string, PassiveAttribute>> = {
  Dexterity: "intelligence",
  Intelligence: "strength",
  Strength: "dexterity",
};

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

/** Runs the actions that do not open the picker. */
function useClickRunner(
  options: AttributeChoiceOptions,
): (nodeId: number, action: ClickAction) => unknown {
  const { choices, onNodeClick } = options;
  return useCallback(
    (nodeId, action) => {
      if (action.kind === "switch") {
        return choices?.onNodeAttribute(nodeId, action.attribute);
      }
      if (action.kind === "allocate") {
        choices?.onPathAttribute(action.attribute);
      }
      return onNodeClick(nodeId);
    },
    [choices, onNodeClick],
  );
}

/**
 * The clicks on `PoE` 2 attribute nodes, as in upstream `PassiveTreeView.lua`. A right click
 * switches an allocated node to the next attribute, or allocates the node with the last one.
 */
function useAttributeChoice(options: AttributeChoiceOptions): AttributeChoiceController {
  const { allocated, buildGeneration, choices, nodes, pathTo } = options;
  const heldAttribute = useHeldAttribute(choices !== undefined);
  const nodeById = useMemo(() => new Map(nodes.map((node) => [node.id, node])), [nodes]);
  const [picker, setPicker] = useState<PickerState>();
  const target = pickerTarget(picker, nodeById, options);
  const run = useClickRunner(options);

  const handleNodeClick = useCallback(
    (nodeId: number): unknown => {
      const reachable = choices !== undefined && pathTo(nodeId) !== undefined;
      const action = leftClickAction({
        allocated: allocated.has(nodeId),
        attributeNode: reachable && nodeById.get(nodeId)?.choice?.kind === "attribute",
        held: reachable ? heldAttribute() : undefined,
      });
      if (action.kind === "ask") {
        setPicker({ buildGeneration, nodeId });
        return false;
      }
      setPicker(undefined);
      return run(nodeId, action);
    },
    [allocated, buildGeneration, choices, heldAttribute, nodeById, pathTo, run],
  );

  const handleNodeContextMenu = useCallback(
    (node: TreeNodeView): boolean => {
      if (choices === undefined || node.choice?.kind !== "attribute") {
        return false;
      }
      setPicker(undefined);
      const attribute = heldAttribute() ?? NEXT_ATTRIBUTE[node.name] ?? choices.pathAttribute;
      if (allocated.has(node.id)) {
        run(node.id, { attribute, kind: "switch" });
      } else if (pathTo(node.id) !== undefined) {
        run(node.id, { attribute, kind: "allocate" });
      }
      return true;
    },
    [allocated, choices, heldAttribute, pathTo, run],
  );

  return {
    handleChoose: (attribute) => {
      setPicker(undefined);
      if (target !== undefined) {
        run(target.id, { attribute, kind: "allocate" });
      }
    },
    handleClose: useCallback(() => {
      setPicker(undefined);
    }, []),
    handleNodeClick,
    handleNodeContextMenu,
    target,
  };
}

export { useAttributeChoice };
export type { AttributeChoices };
