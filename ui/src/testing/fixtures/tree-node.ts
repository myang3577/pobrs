// Tree nodes for tests.

// Null values mirror Rust.
/* oxlint-disable unicorn/no-null */

import type { TreeNodeView } from "../../backend/types";

/** A main tree node at the origin with no stats. `fields` sets the other values. */
function treeNodeView(fields: Partial<TreeNodeView> & Pick<TreeNodeView, "id">): TreeNodeView {
  return {
    ascendancy: false,
    ascendancy_name: null,
    granted_skills: [],
    kind: "normal",
    mastery_effects: [],
    name: `Node ${fields.id}`,
    stats: [],
    threshold_attributes: [],
    unsupported_lines: [],
    x: 0,
    y: 0,
    ...fields,
  };
}

export { treeNodeView };
