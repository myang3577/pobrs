// Props, DOM nodes, and events are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { TattooView, TreeNodeView } from "../../../backend/types";
import { useCallback, useMemo, useRef, useState } from "react";

const NO_TATTOOS: readonly TattooView[] = [];

/** The tattoos of the build and the edits that change them. */
interface TattooChoices {
  /** The stat lines of each tattoo on the tree, without runegrafts. */
  readonly applied: readonly (readonly string[])[];
  readonly onSetTattoo: (nodeId: number, name: string | null) => void;
}

interface TattooChoiceOptions {
  readonly allocated: ReadonlySet<number>;
  readonly buildGeneration: number | undefined;
  /** `undefined` when the build has no tattoos. */
  readonly choices: TattooChoices | undefined;
  readonly nodes: readonly TreeNodeView[];
  readonly groups: readonly (readonly TattooView[])[];
  /** Opens the effects of an allocated mastery. */
  readonly onOpenMastery: (nodeId: number) => void;
}

interface TattooTarget {
  readonly node: TreeNodeView;
  readonly tattoos: readonly TattooView[];
}

interface TattooChoiceController {
  readonly target: TattooTarget | undefined;
  /** Whether the popup lists the legacy tattoos (`showLegacyTattoo`). */
  readonly showLegacy: boolean;
  readonly handleShowLegacy: (show: boolean) => void;
  /** The tattoo that the user last added to a node of the tattoo group of `node`. */
  readonly rememberedTattoo: (node: TreeNodeView) => string | undefined;
  /** Remembers the tattoo of the group of `node`. */
  readonly handleRemember: (node: TreeNodeView, tattoo: string) => void;
  /** Forgets the tattoo of the group of `node`. */
  readonly handleForget: (node: TreeNodeView) => void;
  readonly handleClose: () => void;
  /** Returns whether it handled the right click. */
  readonly handleNodeContextMenu: (node: TreeNodeView) => boolean;
}

interface PickerState {
  readonly buildGeneration: number | undefined;
  readonly nodeId: number;
}

function tattoosOf(
  node: TreeNodeView,
  groups: TattooChoiceOptions["groups"],
): readonly TattooView[] {
  if (node.choice?.kind === "tattoo") {
    return groups[node.choice.group] ?? NO_TATTOOS;
  }
  return NO_TATTOOS;
}

/**
 * The key of the remembered tattoo of a node. Upstream remembers it by node name
 * (`defaultTattoo`); the view has the name of the tattoo on a tattooed node, so the nodes of a
 * tattoo group share it.
 */
function memoryKey(node: TreeNodeView): string {
  if (node.choice?.kind === "tattoo") {
    return `group:${node.choice.group}`;
  }
  return `node:${node.id}`;
}

function targetOf(
  picker: PickerState | undefined,
  nodeById: ReadonlyMap<number, TreeNodeView>,
  options: TattooChoiceOptions,
): TattooTarget | undefined {
  const isCurrent = picker?.buildGeneration === options.buildGeneration;
  const node = nodeById.get(picker?.nodeId ?? Number.NaN);
  if (!isCurrent || node === undefined || options.choices === undefined) {
    return undefined;
  }
  return { node, tattoos: tattoosOf(node, options.groups) };
}

/**
 * The right clicks on `PoE` 1 nodes that accept a tattoo or runegraft, as in upstream
 * `PassiveTreeView.lua`. An allocated mastery without a runegraft opens its effects instead.
 */
function useTattooChoice(options: TattooChoiceOptions): TattooChoiceController {
  const { allocated, buildGeneration, choices, nodes, onOpenMastery } = options;
  const nodeById = useMemo(() => new Map(nodes.map((node) => [node.id, node])), [nodes]);
  const [picker, setPicker] = useState<PickerState>();
  const [showLegacy, setShowLegacy] = useState(false);
  const remembered = useRef(new Map<string, string>());

  const handleNodeContextMenu = useCallback(
    (node: TreeNodeView): boolean => {
      const replaced = node.replaced === true;
      if (choices === undefined || (!replaced && node.choice?.kind !== "tattoo")) {
        setPicker(undefined);
        return false;
      }
      if (!replaced && node.kind === "mastery" && allocated.has(node.id)) {
        setPicker(undefined);
        onOpenMastery(node.id);
        return true;
      }
      setPicker({ buildGeneration, nodeId: node.id });
      return true;
    },
    [allocated, buildGeneration, choices, onOpenMastery],
  );

  const handleClose = useCallback(() => {
    setPicker(undefined);
  }, []);

  return {
    handleClose,
    handleForget: (node) => {
      remembered.current.delete(memoryKey(node));
    },
    handleNodeContextMenu,
    handleRemember: (node, tattoo) => {
      remembered.current.set(memoryKey(node), tattoo);
    },
    handleShowLegacy: setShowLegacy,
    rememberedTattoo: (node) => remembered.current.get(memoryKey(node)),
    showLegacy,
    target: targetOf(picker, nodeById, options),
  };
}

export { useTattooChoice };
export type { TattooChoices };
