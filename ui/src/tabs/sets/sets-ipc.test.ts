// Indexes and counts read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Mock backend and IPC payloads use null for Rust Option::None.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { afterEach, describe, expect, it, vi } from "vitest";
import type { BuildView } from "../../backend/types";
import { createIpcClient } from "../../backend/ipc";
import { createMockClient } from "../../backend/mock-backend";
import { demoBuild } from "../../backend/mock-demo";

afterEach(() => {
  Reflect.deleteProperty(globalThis, "__TAURI_INTERNALS__");
});

describe("set management IPC and mock backend", () => {
  it("forwards create_set, duplicate_set, rename_set, and delete_set over Tauri IPC", async () => {
    const fixture: BuildView = demoBuild("poe1", false);
    const invoke = vi
      .fn<(cmd: string, args?: Record<string, unknown>) => Promise<BuildView>>()
      .mockResolvedValue(fixture);
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });
    const ipc = createIpcClient();

    await ipc.createSet("item_set", "Boss Gear", true);
    await ipc.duplicateSet({ activate: true, kind: "skill_set", setId: 1, title: null });
    await ipc.renameSet("tree_spec", 2, "Endgame");
    await ipc.deleteSet("config_set", 2);

    expect(invoke.mock.calls).toStrictEqual([
      ["create_set", { activate: true, kind: "item_set", title: "Boss Gear" }],
      ["duplicate_set", { activate: true, kind: "skill_set", setId: 1, title: null }],
      ["rename_set", { kind: "tree_spec", setId: 2, title: "Endgame" }],
      ["delete_set", { kind: "config_set", setId: 2 }],
    ]);
  });

  it("forwards convert_tree_spec and convert_all_tree_specs over Tauri IPC", async () => {
    const invoke = vi
      .fn<(cmd: string, args?: Record<string, unknown>) => Promise<BuildView>>()
      .mockResolvedValue(demoBuild("poe1", false));
    Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });
    const ipc = createIpcClient();

    await ipc.convertTreeSpec("3_29", true);
    await ipc.convertAllTreeSpecs("3_30");

    expect(invoke.mock.calls).toStrictEqual([
      ["convert_tree_spec", { keepOriginal: true, version: "3_29" }],
      ["convert_all_tree_specs", { version: "3_30" }],
    ]);
  });

  it("rejects deleting the last set and blank renames in mock backend", async () => {
    const client = createMockClient();
    await client.newBuild("poe1");

    await expect(client.deleteSet("item_set", 1)).rejects.toThrow(
      "cannot delete the last item set",
    );
    await expect(client.renameSet("item_set", 1, "   ")).rejects.toThrow("set title is empty");
  });

  it("re-indexes tree specs on delete and restores via undo/redo in mock backend", async () => {
    const client = createMockClient();
    await client.newBuild("poe1");
    const created = await client.createSet("tree_spec", "Endgame", true);
    const deleted = await client.deleteSet("tree_spec", 1);
    const undone = await client.undoBuild();
    const redone = await client.redoBuild();

    expect([created.active_spec, deleted.active_spec, undone.active_spec]).toStrictEqual([2, 1, 2]);
    expect(deleted.tree_specs).toStrictEqual([{ id: 1, older_version: null, title: "Endgame" }]);
    expect(undone.tree_specs).toHaveLength(2);
    expect(redone.tree_specs).toStrictEqual([{ id: 1, older_version: null, title: "Endgame" }]);
  });
});
