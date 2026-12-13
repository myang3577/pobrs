// Props, DOM nodes, and events are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  AllocMode,
  NodeVariantInput,
  NodeVariantView,
  TreeNodeView,
} from "../../../backend/types";
import { useCallback, useMemo, useState } from "react";

/** The variants of the build and the edit that chooses one. */
interface VariantChoices {
  /** The chosen variant of each multiple-choice variant node, by node ID. */
  readonly chosen: Readonly<Record<number, number>>;
  /** Chooses a variant. An unallocated node is allocated with the path of the input. */
  readonly onChoose: (input: NodeVariantInput) => void;
}

interface VariantChoiceOptions {
  readonly allocated: ReadonlySet<number>;
  readonly buildGeneration: number | undefined;
  /** `undefined` when the build has no variant nodes. */
  readonly choices: VariantChoices | undefined;
  readonly nodes: readonly TreeNodeView[];
  readonly pathIn: (nodeId: number, mode: AllocMode) => readonly number[] | undefined;
}

interface VariantTarget {
  readonly node: TreeNodeView;
  readonly variants: readonly NodeVariantView[];
  /** The chosen variant, if the node has one. */
  readonly chosen: number | undefined;
}

interface VariantChoiceController {
  /** The variant node whose picker is open. */
  readonly target: VariantTarget | undefined;
  readonly handleChoose: (effectId: number) => void;
  readonly handleClose: () => void;
  /** Returns whether it handled the left click. */
  readonly handleNodeClick: (nodeId: number, mode: AllocMode) => boolean;
  /** Returns whether it handled the right click. */
  readonly handleNodeContextMenu: (node: TreeNodeView) => boolean;
}

interface PickerState {
  readonly buildGeneration: number | undefined;
  readonly nodeId: number;
  readonly mode: AllocMode;
  /** The path that allocates the node. Empty for an allocated node. */
  readonly path: readonly number[];
}

const NO_PATH: readonly number[] = [];

function variantsOf(node: TreeNodeView | undefined): readonly NodeVariantView[] | undefined {
  if (node?.choice?.kind !== "variant") {
    return undefined;
  }
  return node.choice.variants;
}

function targetOf(
  picker: PickerState | undefined,
  nodeById: ReadonlyMap<number, TreeNodeView>,
  options: VariantChoiceOptions,
): VariantTarget | undefined {
  const node = nodeById.get(picker?.nodeId ?? Number.NaN);
  const variants = variantsOf(node);
  const { buildGeneration, choices } = options;
  if (
    picker?.buildGeneration !== buildGeneration ||
    choices === undefined ||
    node === undefined ||
    variants === undefined
  ) {
    return undefined;
  }
  return { chosen: choices.chosen[node.id], node, variants };
}

/**
 * The clicks on `PoE` 2 multiple-choice variant nodes, as in upstream `PassiveTreeView.lua`. A
 * left click on a node that the build can allocate, or a right click on an allocated node, opens
 * the variants (`TreeTab:ModifyVariantPopup`).
 */
function useVariantChoice(options: VariantChoiceOptions): VariantChoiceController {
  const { allocated, buildGeneration, choices, nodes, pathIn } = options;
  const nodeById = useMemo(() => new Map(nodes.map((node) => [node.id, node])), [nodes]);
  const [picker, setPicker] = useState<PickerState>();
  const target = targetOf(picker, nodeById, options);

  const handleNodeClick = useCallback(
    (nodeId: number, mode: AllocMode): boolean => {
      setPicker(undefined);
      const variants = variantsOf(nodeById.get(nodeId));
      if (choices === undefined || variants === undefined || allocated.has(nodeId)) {
        return false;
      }
      const path = pathIn(nodeId, mode);
      if (path === undefined) {
        return false;
      }
      setPicker({ buildGeneration, mode, nodeId, path });
      return true;
    },
    [allocated, buildGeneration, choices, nodeById, pathIn],
  );

  const handleNodeContextMenu = useCallback(
    (node: TreeNodeView): boolean => {
      setPicker(undefined);
      if (choices === undefined || !allocated.has(node.id) || variantsOf(node) === undefined) {
        return false;
      }
      setPicker({ buildGeneration, mode: 0, nodeId: node.id, path: NO_PATH });
      return true;
    },
    [allocated, buildGeneration, choices],
  );

  return {
    handleChoose: (effectId) => {
      setPicker(undefined);
      if (picker !== undefined && target !== undefined) {
        const { mode, nodeId, path } = picker;
        choices?.onChoose({ effectId, mode, nodeId, path });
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

export { useVariantChoice };
export type { VariantChoices };
