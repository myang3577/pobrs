// The mock implements the async IpcClient interface without waiting.
/* oxlint-disable typescript/require-await */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { BuildView, IpcClient, StatMap, TreeGraphView } from "../../types";
import { allocateNodes, mockNodePower, toggleNode } from "./index";
import {
  previewChoice,
  previewMasteryEffect,
  previewNodeDiff,
  previewNodesAllocation,
  recalculate,
  setMasteryEffect,
} from "../../mock-stats";
import { setNodeAttribute, setNodeNote, setNodeTattoo } from "./choices";
import { createTreeSpecMockCommands } from "./tree-specs";
import { createTreeToolsMockCommands } from "./tree-tools";
import { demoTree } from "./demo-tree";
import { setTreeJewel } from "../../mock-edits";

type PassiveMockCommands = Pick<
  IpcClient,
  | "allocatePassiveNodes"
  | "computeNodePower"
  | "previewMasteryEffect"
  | "previewNodeTattoo"
  | "previewNodeToggle"
  | "previewNodesAllocation"
  | "removeAllTattoos"
  | "setMasteryEffect"
  | "setNodeAttribute"
  | "setNodeNote"
  | "setNodeTattoo"
  | "setPathAttribute"
  | "setTreeJewel"
  | "togglePassiveNode"
>;

interface PassiveMockContext {
  readonly edit: (fn: (build: BuildView) => BuildView) => BuildView;
  /** Replaces the active build without an undo step. */
  readonly keepChoice: (build: BuildView) => BuildView;
  readonly loadedContext: () => {
    readonly baseStats: StatMap;
    readonly build: BuildView;
    readonly tree: TreeGraphView;
  };
  readonly requireBuild: () => BuildView;
}

/** Creates the mock IPC handlers for allocation, node power, and the choices on nodes. */
function createPassiveMockCommands(
  context: PassiveMockContext,
): PassiveMockCommands &
  ReturnType<typeof createTreeSpecMockCommands> &
  ReturnType<typeof createTreeToolsMockCommands> {
  const { edit, keepChoice, loadedContext, requireBuild } = context;
  return {
    ...createTreeSpecMockCommands(context),
    ...createTreeToolsMockCommands(context),
    allocatePassiveNodes: async (nodeIds, weaponSet) =>
      edit((build) => allocateNodes(build, nodeIds, { tree: demoTree(build.game), weaponSet })),
    computeNodePower: async (stat, weaponSet) => {
      const { baseStats, build, tree } = loadedContext();
      return mockNodePower(build, stat, {
        evaluate: (path) =>
          recalculate(allocateNodes(build, path, { tree, weaponSet }), baseStats, tree).stats,
        tree,
        weaponSet,
      });
    },
    previewMasteryEffect: async (nodeId, effectId) => {
      const loaded = loadedContext();
      return previewMasteryEffect(loaded.build, { effectId, nodeId }, loaded);
    },
    previewNodeTattoo: async (nodeId, name) => {
      const loaded = loadedContext();
      const next = setNodeTattoo(loaded.build, nodeId, { name, tree: loaded.tree });
      return previewChoice(loaded.build, next, { ...loaded, nodeId });
    },
    previewNodeToggle: async (nodeId, weaponSet) => {
      const loaded = loadedContext();
      return previewNodeDiff(loaded.build, nodeId, { ...loaded, weaponSet });
    },
    previewNodesAllocation: async (nodeIds, weaponSet) => {
      const loaded = loadedContext();
      return previewNodesAllocation(loaded.build, nodeIds, { ...loaded, weaponSet });
    },
    removeAllTattoos: async () => edit((build) => ({ ...build, node_overrides: [] })),
    setMasteryEffect: async (nodeId, effectId) =>
      edit((build) => setMasteryEffect(build, { effectId, nodeId }, demoTree(build.game))),
    setNodeAttribute: async (nodeId, attribute) =>
      edit((build) => setNodeAttribute(build, nodeId, { attribute, tree: demoTree(build.game) })),
    setNodeNote: async (nodeId, text) => edit((build) => setNodeNote(build, nodeId, text)),
    setNodeTattoo: async (nodeId, name) =>
      edit((build) => setNodeTattoo(build, nodeId, { name, tree: demoTree(build.game) })),
    setPathAttribute: async (attribute) =>
      keepChoice({ ...requireBuild(), path_attribute: attribute }),
    setTreeJewel: async (nodeId, itemId) => edit((build) => setTreeJewel(build, nodeId, itemId)),
    togglePassiveNode: async (nodeId, weaponSet) =>
      edit((build) => toggleNode(build, nodeId, { tree: demoTree(build.game), weaponSet })),
  };
}

export { createPassiveMockCommands };
