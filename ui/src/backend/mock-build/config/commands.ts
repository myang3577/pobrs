// The commands mirror the async IPC client, so they return promises without awaiting.
/* oxlint-disable typescript/require-await */

import type { BuildView, IpcClient, StatMap, TreeGraphView } from "../../types";
import { removeConfig, setConfig, setCustomModBlocks } from "./index";
import { previewMockConfigValue } from "./preview";

/** The loaded build with the base stats and the tree of its game. */
interface LoadedPreview {
  readonly build: BuildView;
  readonly baseStats: StatMap;
  readonly tree: TreeGraphView;
}

type ConfigMockCommands = Pick<
  IpcClient,
  "previewConfigValue" | "removeConfigInput" | "setConfigInput" | "setCustomModBlocks"
>;

/** The mock commands of the Configuration tab: its edits and the stat change of a value. */
function createConfigMockCommands(
  edit: (fn: (build: BuildView) => BuildView) => BuildView,
  runPreview: <TResult>(fn: (ctx: LoadedPreview) => TResult) => Promise<TResult>,
): ConfigMockCommands {
  return {
    previewConfigValue: async (id, value) =>
      runPreview((ctx) => previewMockConfigValue(ctx, id, value)),
    removeConfigInput: async (name) => edit((build) => removeConfig(build, name)),
    setConfigInput: async (name, value) => edit((build) => setConfig(build, name, value)),
    setCustomModBlocks: async (blocks) => edit((build) => setCustomModBlocks(build, blocks)),
  };
}

export { createConfigMockCommands };
