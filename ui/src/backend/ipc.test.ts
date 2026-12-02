// Test bodies read as one sequence of user steps.

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { afterEach, describe, expect, it, vi } from "vitest";
import { createIpcClient, errorMessage } from "./ipc";
import type { Mock } from "vitest";

afterEach(() => {
  Reflect.deleteProperty(globalThis, "__TAURI_INTERNALS__");
});

type InvokeFn = (command: string, args?: Record<string, unknown>) => Promise<unknown>;
type MockInvoke = Mock<InvokeFn>;

/** Installs a Tauri `invoke` that resolves to an empty object. */
function installInvoke(): MockInvoke {
  const invoke: MockInvoke = vi.fn<InvokeFn>();
  invoke.mockResolvedValue({});
  Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });
  return invoke;
}

describe("ipc client", () => {
  it("calls the Tauri commands with their arguments", async () => {
    const invoke = installInvoke();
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

  it("calls the edit and export commands with camelCase arguments", async () => {
    const invoke = installInvoke();
    const client = createIpcClient();

    await client.togglePassiveNode(42);
    await client.toggleSkillGroup(1);
    await client.toggleGem(1, 2);
    await client.setConfigInput("enemyLevel", { type: "number", value: 84 });
    await client.setConfigInput("usePowerCharges", { type: "bool", value: true });
    await client.updateNotes("notes");
    await client.exportBuild();

    expect(invoke.mock.calls).toStrictEqual([
      ["toggle_passive_node", { nodeId: 42 }],
      ["toggle_skill_group", { groupIndex: 1 }],
      ["toggle_gem", { gemIndex: 2, groupIndex: 1 }],
      ["set_config_input", { name: "enemyLevel", value: { type: "number", value: 84 } }],
      ["set_config_input", { name: "usePowerCharges", value: { type: "bool", value: true } }],
      ["update_notes", { notes: "notes" }],
      ["export_build"],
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
