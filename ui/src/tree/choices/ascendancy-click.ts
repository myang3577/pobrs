// Props, DOM nodes, and events are mutable types that the rule rejects.

import type {
  AscendancyView,
  ClassChangeInput,
  TreeGraphView,
  TreeNodeView,
} from "../../backend/types";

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
  // An ascendancy without nodes, such as Abyssal Lich, uses the nodes of another one of its class.
  const current = tree.ascendancies?.find((entry) => entry.name === choices.ascendancyName);
  return (
    current !== undefined && !tree.nodes.some((node) => node.ascendancy_name === current.node_name)
  );
}

/**
 * Selects the ascendancy or bloodline of an unallocated node, with its class, as in upstream
 * `PassiveTreeView.lua`. Returns `false` when the build already has it.
 */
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
      nodeId: node.id,
    });
    return true;
  }
  return false;
}

export { selectAscendancyOf };
export type { ClassChoices };
