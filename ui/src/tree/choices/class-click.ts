// Null values mirror Rust Option<String> IPC parameters.
/* oxlint-disable unicorn/no-null */

import type {
  AscendancyView,
  ClassChangeInput,
  TreeGraphView,
  TreeNodeView,
} from "../../backend/types";
import { isVariantPreview } from "./variants/variant-visibility";

/** The class of the build and the edits that change it. */
interface ClassChoices {
  readonly ascendancyName: string | null;
  readonly className: string | null;
  /** Bloodline ID. `0` for none. */
  readonly secondaryAscendancy: number;
  /** Changes the class. It can ask the user about the allocated nodes first. */
  readonly onChangeClass: (change: Omit<ClassChangeInput, "connect">) => void;
  readonly onSelectBloodline: (id: number, nodeId: number) => void;
}

type ClassAscendancy = Extract<AscendancyView, { readonly kind: "class" }>;

/** Whether the build already has the ascendancy. */
function isSelected(tree: TreeGraphView, clicked: ClassAscendancy, choices: ClassChoices): boolean {
  if (clicked.name === choices.ascendancyName) {
    return true;
  }
  if (clicked.class_name !== choices.className) {
    return false;
  }
  // An ascendancy such as Abyssal Lich uses the nodes of another one of its class.
  const current = tree.ascendancies?.find((entry) => entry.name === choices.ascendancyName);
  return current?.node_name === clicked.node_name;
}

/** Selects the class of a `PoE` 1 class start. */
function selectStartClass({ choice }: TreeNodeView, choices: ClassChoices): boolean {
  if (choice?.kind !== "class" || choice.class_name === choices.className) {
    return false;
  }
  choices.onChangeClass({ ascendancyName: null, className: choice.class_name, nodeId: null });
  return true;
}

/**
 * The clicked node that a class change allocates. As in upstream, the ascendancy changes, but a
 * preview node has no path to allocate.
 */
function allocatedAfterChange(node: TreeNodeView): number | null {
  if (isVariantPreview(node)) {
    return null;
  }
  return node.id;
}

/** Selects the ascendancy of an ascendancy node, with its class, or the bloodline of its node. */
function selectAscendancyOf(
  node: TreeNodeView,
  tree: TreeGraphView,
  choices: ClassChoices,
): boolean {
  const clicked = tree.ascendancies?.find((entry) => entry.node_name === node.ascendancy_name);
  if (clicked?.kind === "bloodline" && clicked.id !== choices.secondaryAscendancy) {
    choices.onSelectBloodline(clicked.id, node.id);
    return true;
  }
  if (clicked?.kind === "class" && !isSelected(tree, clicked, choices)) {
    choices.onChangeClass({
      ascendancyName: clicked.name,
      className: clicked.class_name,
      nodeId: allocatedAfterChange(node),
    });
    return true;
  }
  return false;
}

/**
 * Selects the class, ascendancy, or bloodline of an unallocated node, as in upstream
 * `PassiveTreeView.lua`. Returns `false` when the build already has it.
 */
function selectClassOf(node: TreeNodeView, tree: TreeGraphView, choices: ClassChoices): boolean {
  return selectStartClass(node, choices) || selectAscendancyOf(node, tree, choices);
}

export { selectClassOf };
export type { ClassChoices };
