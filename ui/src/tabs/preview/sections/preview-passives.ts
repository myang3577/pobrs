import type { BuildView, TreeGraphView, TreeNodeView } from "../../../backend/types";

const MIN_ALLOCATED_NODES = 1;
const EQUAL = 0;

interface PreviewPassiveEntry {
  readonly id: number;
  readonly name: string;
}

interface PreviewPassiveListsData {
  readonly ascendancyNotables: readonly PreviewPassiveEntry[];
  readonly keystones: readonly PreviewPassiveEntry[];
  readonly notables: readonly PreviewPassiveEntry[];
}

type PassiveBucketKey = keyof PreviewPassiveListsData;

function comparePassiveEntries(left: PreviewPassiveEntry, right: PreviewPassiveEntry): number {
  const byName = left.name.localeCompare(right.name);
  if (byName !== EQUAL) {
    return byName;
  }
  return left.id - right.id;
}

function indexTreeNodes(
  build: BuildView,
  tree: TreeGraphView | undefined,
): ReadonlyMap<number, TreeNodeView> {
  const byId = new Map<number, TreeNodeView>();
  if (tree !== undefined) {
    for (const node of tree.nodes) {
      byId.set(node.id, node);
    }
  }
  for (const node of build.cluster_graph.nodes) {
    byId.set(node.id, node);
  }
  return byId;
}

function createNameResolver(build: BuildView): (node: TreeNodeView) => string {
  const overrideById = new Map(build.node_overrides.map((entry) => [entry.node_id, entry.name]));
  // Additive Timeless Jewels keep the node (and any tattoo) name.
  const timelessById = new Map(
    build.tree_annotations.timeless_nodes
      .filter((entry) => entry.replaced)
      .map((entry) => [entry.node_id, entry.display_name]),
  );
  return (node: TreeNodeView): string => {
    const timelessName = timelessById.get(node.id);
    if (timelessName !== undefined && timelessName !== "") {
      return timelessName;
    }
    const overrideName = overrideById.get(node.id);
    if (overrideName !== undefined && overrideName !== "") {
      return overrideName;
    }
    return node.name;
  };
}

function passiveCategory(node: TreeNodeView): PassiveBucketKey | undefined {
  if (node.kind === "keystone") {
    return "keystones";
  }
  if (node.kind === "notable" && node.ascendancy) {
    return "ascendancyNotables";
  }
  if (node.kind === "notable") {
    return "notables";
  }
  return undefined;
}

/** Whether the build allocates any passive beyond a single start node. */
function hasAllocatedTree(build: BuildView): boolean {
  return new Set(build.allocated_nodes).size > MIN_ALLOCATED_NODES;
}

/**
 * Extracts allocated keystones, ascendancy notables, and notables from the static tree and
 * mounted cluster jewel subgraphs, applying Timeless Jewel display names and node overrides.
 */
function buildPreviewPassives(
  build: BuildView,
  tree: TreeGraphView | undefined,
): PreviewPassiveListsData {
  const nodeById = indexTreeNodes(build, tree);
  const resolveName = createNameResolver(build);
  const buckets: Record<PassiveBucketKey, PreviewPassiveEntry[]> = {
    ascendancyNotables: [],
    keystones: [],
    notables: [],
  };

  for (const nodeId of new Set(build.allocated_nodes)) {
    const node = nodeById.get(nodeId);
    if (node !== undefined) {
      const category = passiveCategory(node);
      if (category !== undefined) {
        buckets[category].push({ id: node.id, name: resolveName(node) });
      }
    }
  }

  return {
    ascendancyNotables: buckets.ascendancyNotables.toSorted(comparePassiveEntries),
    keystones: buckets.keystones.toSorted(comparePassiveEntries),
    notables: buckets.notables.toSorted(comparePassiveEntries),
  };
}

export { buildPreviewPassives, hasAllocatedTree };
export type { PreviewPassiveEntry, PreviewPassiveListsData };
