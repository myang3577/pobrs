// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { afterEach, describe, expect, it, vi } from "vitest";
import { createIpcClient, errorMessage } from "./ipc";

afterEach(() => {
  Reflect.deleteProperty(globalThis, "__TAURI_INTERNALS__");
});

describe("ipc client", () => {
  it("calls the Tauri commands with their arguments", async () => {
    const invoke = vi.fn<(command: string, args?: Record<string, unknown>) => Promise<unknown>>();
    invoke.mockResolvedValue({});
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });
    const client = createIpcClient();

    await client.getAppStatus();
    await client.switchGame("poe2");
    await client.importBuild("<PathOfBuilding/>");
    await client.loadGameData("poe1", "/data");
    await client.getBuildView();
    await client.getTreeViewportData("poe2");

    expect(invoke.mock.calls).toStrictEqual([
      ["get_app_status"],
      ["switch_game", { game: "poe2" }],
      ["import_build", { input: "<PathOfBuilding/>" }],
      ["load_game_data", { dir: "/data", game: "poe1" }],
      ["get_build_view"],
      ["get_tree_viewport_data", { game: "poe2" }],
    ]);
  });

  it("maps a missing build to undefined", async () => {
    const invoke = vi.fn<(command: string) => Promise<unknown>>();
    // Tauri serializes `None` as JSON null.
    invoke.mockResolvedValue(JSON.parse("null"));
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });
    await expect(createIpcClient().getBuildView()).resolves.toBeUndefined();
  });

  it("falls back to the mock outside Tauri", async () => {
    const status = await createIpcClient().getAppStatus();
    expect(status.active_game).toBe("poe1");
    expect(status.loaded_games).toStrictEqual([]);
  });

  it("reads Tauri string errors", () => {
    expect(errorMessage("share code is invalid")).toBe("share code is invalid");
    expect(errorMessage(new Error("boom"))).toBe("boom");
  });
});
