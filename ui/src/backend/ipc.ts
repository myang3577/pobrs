// The Rust serde types define the payloads. Tauri names its global with underscores.
/* oxlint-disable typescript/no-unsafe-type-assertion, eslint/no-underscore-dangle */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  AppStatus,
  BuildImportSummary,
  BuildView,
  Game,
  IpcClient,
  TreeGraphView,
} from "./types";
import { createMockClient } from "./mock-backend";

type Invoke = (command: string, args?: Record<string, unknown>) => Promise<unknown>;

interface TauriGlobal {
  readonly __TAURI_INTERNALS__?: { readonly invoke: Invoke };
}

/** Returns the Tauri `invoke` function, or `undefined` in a plain browser or a test. */
function tauriInvoke(): Invoke | undefined {
  const internals = (globalThis as TauriGlobal).__TAURI_INTERNALS__;
  return internals?.invoke;
}

/** Wraps `invoke`. A command that returns `None` resolves to `null`. The client maps it. */
function createTauriClient(invoke: Invoke): IpcClient {
  return {
    getAppStatus: async () => (await invoke("get_app_status")) as AppStatus,
    getBuildView: async () => {
      const view = (await invoke("get_build_view")) as BuildView | null;
      return view ?? undefined;
    },
    getTreeViewportData: async (game: Game) => {
      const graph = (await invoke("get_tree_viewport_data", { game })) as TreeGraphView | null;
      return graph ?? undefined;
    },
    importBuild: async (input: string) =>
      (await invoke("import_build", { input })) as BuildImportSummary,
    loadGameData: async (game: Game, dir: string) =>
      (await invoke("load_game_data", { dir, game })) as AppStatus,
    switchGame: async (game: Game) => (await invoke("switch_game", { game })) as AppStatus,
  };
}

/** Uses the Tauri backend when present, and the in-memory mock otherwise. */
function createIpcClient(): IpcClient {
  const invoke = tauriInvoke();
  if (invoke === undefined) {
    return createMockClient();
  }
  return createTauriClient(invoke);
}

/** Converts a rejected IPC call to display text. Tauri rejects with the error string. */
function errorMessage(error: unknown): string {
  if (error instanceof Error) {
    return error.message;
  }
  return String(error);
}

export { createIpcClient, errorMessage };
