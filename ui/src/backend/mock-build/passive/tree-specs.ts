// The mock implements the async IpcClient interface without waiting.
/* oxlint-disable typescript/require-await */

// Zero refunded nodes is no refund.
/* oxlint-disable eslint/no-magic-numbers */

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

import type { BuildView, StatMap, TreeGraphView } from "../../types";
import type { SpecRefund, TreeSpecCommands, TreeSpecRow } from "../../types/tree/specs";
import { applySnapshot, getSetSnapshots, readSnapshot } from "../sets/snapshots";
import { previewChoice, previewNodesAllocation } from "../../mock-stats";
import { TREE_VERSIONS } from "./demo-tree";
import { TREE_VERSION_MOCK_COMMANDS } from "./tree-versions";

/** An ascendancy refund costs five passive refunds, as upstream. */
const ASCENDANCY_REFUND_FACTOR = 5;

interface TreeSpecMockContext {
  readonly loadedContext: () => {
    readonly baseStats: StatMap;
    readonly build: BuildView;
    readonly tree: TreeGraphView;
  };
  readonly requireBuild: () => BuildView;
}

/** The build with the spec `specId` active. */
function withSpec(build: BuildView, specId: number): BuildView {
  if (!build.tree_specs.some((spec) => spec.id === specId)) {
    throw new Error(`tree spec ${specId} not found`);
  }
  if (specId === build.active_spec) {
    return build;
  }
  return applySnapshot(build, readSnapshot(getSetSnapshots(build), "tree_spec", specId));
}

function specRow(build: BuildView, specId: number): TreeSpecRow {
  const spec = withSpec(build, specId);
  return {
    ascendancy_name: build.ascend_class_name,
    class_name: build.class_name ?? "",
    id: specId,
    points_used: spec.allocation_counts.points,
    title: build.tree_specs.find((each) => each.id === specId)?.title ?? "Default",
    version: TREE_VERSIONS[build.game].replace("_", "."),
    version_is_latest: true,
  };
}

/** The refund of a switch from `build` to `target`, like `AppState::tree_spec_tooltip`. */
function refundOf(build: BuildView, target: BuildView, tree: TreeGraphView): SpecRefund | null {
  const kept = new Set(target.allocated_nodes);
  const refunded = tree.nodes.filter(
    (node) =>
      build.allocated_nodes.includes(node.id) && !kept.has(node.id) && node.kind !== "start",
  );
  const ascendancy = refunded.filter((node) => node.ascendancy).length;
  const passive = refunded.length - ascendancy;
  if (refunded.length === 0) {
    return null;
  }
  const price = build.allocation_counts.gold_per_point;
  return {
    ascendancy_nodes: ascendancy,
    gold: passive * price + ascendancy * price * ASCENDANCY_REFUND_FACTOR,
    passive_nodes: passive,
  };
}

/**
 * Creates the mock IPC handlers for the tree spec list, its tooltip, one node alone, and the
 * conversion to another tree version.
 */
function createTreeSpecMockCommands(context: TreeSpecMockContext): TreeSpecCommands {
  return {
    ...TREE_VERSION_MOCK_COMMANDS,
    getTreeSpecTooltip: async (specIndex) => {
      const loaded = context.loadedContext();
      const { build, tree } = loaded;
      const target = withSpec(build, specIndex);
      const sockets = tree.nodes.filter(
        (node) => node.kind === "socket" && target.allocated_nodes.includes(node.id),
      );
      if (specIndex === build.active_spec) {
        return { jewel_sockets: sockets.length, row: specRow(build, specIndex), switch: null };
      }
      const { deltas } = previewChoice(build, target, { ...loaded, nodeId: 0 });
      return {
        jewel_sockets: sockets.length,
        row: specRow(build, specIndex),
        switch: { deltas, refund: refundOf(build, target, tree) },
      };
    },
    listTreeSpecRows: async () => {
      const build = context.requireBuild();
      return build.tree_specs.map((spec) => specRow(build, spec.id));
    },
    previewNodeAlone: async (nodeId, weaponSet) => {
      const loaded = context.loadedContext();
      const { build } = loaded;
      if (!build.allocated_nodes.includes(nodeId)) {
        return previewNodesAllocation(build, [nodeId], { ...loaded, weaponSet });
      }
      const allocated_nodes = build.allocated_nodes.filter((id) => id !== nodeId);
      const preview = previewChoice(build, { ...build, allocated_nodes }, { ...loaded, nodeId });
      return { ...preview, allocated: false };
    },
  };
}

export { createTreeSpecMockCommands };
