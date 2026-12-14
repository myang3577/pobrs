// Mock commands mirror the async Rust commands.
/* oxlint-disable typescript/prefer-readonly-parameter-types, typescript/require-await */

import type { BuildView, Game, IpcClient, StatMap, TreeGraphView } from "../../types";
import { editParty, removeConfig, setConfig, setCustomModBlocks } from "./index";
import { mockCheckCustomModLines, mockModBrowserEntries } from "./mod-browser";
import { previewMockConfigValue, previewMockCustomModBlock } from "./preview";

interface PreviewContext {
  readonly baseStats: StatMap;
  readonly build: BuildView;
  readonly tree: TreeGraphView;
}

interface ConfigMockContext {
  readonly edit: (fn: (build: BuildView) => BuildView) => BuildView;
  readonly loaded: ReadonlySet<Game>;
  readonly runPreview: <TResult>(fn: (ctx: PreviewContext) => TResult) => Promise<TResult>;
}

type ConfigMockCommands = Pick<
  IpcClient,
  | "checkCustomModLines"
  | "editParty"
  | "listModBrowserEntries"
  | "previewConfigValue"
  | "previewCustomModBlock"
  | "removeConfigInput"
  | "setConfigInput"
  | "setCustomModBlocks"
>;

/** Config, custom modifiers, Mod Browser, and Party commands of the in-memory mock backend. */
function createConfigMockCommands({
  edit,
  loaded,
  runPreview,
}: ConfigMockContext): ConfigMockCommands {
  return {
    checkCustomModLines: async (_game, lines) => mockCheckCustomModLines(lines),
    editParty: async (partyEdit) => edit((build) => editParty(build, partyEdit)),
    listModBrowserEntries: async (game) => {
      if (loaded.has(game)) {
        return mockModBrowserEntries(game);
      }
      return [];
    },
    previewConfigValue: async (id, value) =>
      runPreview((ctx) => previewMockConfigValue(ctx, id, value)),
    previewCustomModBlock: async (index, enabled) =>
      runPreview((ctx) => previewMockCustomModBlock(ctx, index, enabled)),
    removeConfigInput: async (name) => edit((build) => removeConfig(build, name)),
    setConfigInput: async (name, value) => edit((build) => setConfig(build, name, value)),
    setCustomModBlocks: async (blocks) => edit((build) => setCustomModBlocks(build, blocks)),
  };
}

export { createConfigMockCommands };
