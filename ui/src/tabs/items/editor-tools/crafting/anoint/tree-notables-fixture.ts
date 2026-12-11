import type { AnointOption } from "./tree-notables";
import type { TreeGraphView } from "../../../../../backend/types";
import { treeNode } from "../../../../../assets/tree-sprites/sprite-fixtures";

function treeFromNotables(notables: readonly AnointOption[]): TreeGraphView {
  return {
    edges: [],
    nodes: notables.map((node) =>
      treeNode(node.id, { kind: "notable", name: node.name, stats: node.stats }),
    ),
    version: "3_30",
  };
}
export { treeFromNotables };
