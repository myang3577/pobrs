// Payload values read clearer as literals.
/* oxlint-disable unicorn/no-null */

import { describe, expect, it, vi } from "vitest";
import { createBuildFileCommands } from "./commands";

const SAVED_LIST = {
  builds: [
    {
      ascend_class_name: "Invoker",
      class_name: "Monk",
      game: "poe2",
      level: 92,
      modified: 1_700_000_000_000,
      path: "F/alpha",
    },
    {
      ascend_class_name: null,
      class_name: null,
      game: null,
      level: null,
      modified: null,
      path: "not a build",
    },
  ],
  folders: [{ modified: 1_700_000_000_000, path: "F" }],
};

const ITEM_ID = 7;
const SHARED_ID = 3;

type Invoke = (command: string, args?: Readonly<Record<string, unknown>>) => Promise<unknown>;

describe("saved build commands", () => {
  it("send the paths and return the list", async () => {
    const invoke = vi.fn<Invoke>().mockResolvedValue(SAVED_LIST);
    const client = createBuildFileCommands(invoke);

    await expect(client.listSavedBuilds()).resolves.toStrictEqual(SAVED_LIST);
    await client.saveBuild("F/alpha");
    await client.deleteSaved("build", "F/alpha");
    await client.createSavedFolder("F");
    await client.renameSaved("folder", "F", "G");
    await client.copySaved("build", "F/alpha", "beta");

    expect(invoke.mock.calls).toStrictEqual([
      ["list_saved_builds"],
      ["save_build", { name: "F/alpha" }],
      ["delete_saved", { kind: "build", path: "F/alpha" }],
      ["create_saved_folder", { path: "F" }],
      ["rename_saved", { from: "F", kind: "folder", to: "G" }],
      ["copy_saved", { from: "F/alpha", kind: "build", to: "beta" }],
    ]);
  });

  it("reject a bad list", async () => {
    const [build] = SAVED_LIST.builds;
    const answers: readonly (readonly [unknown, string])[] = [
      [["alpha"], "expected response to be an object"],
      [{ builds: [{ ...build, game: "poe3" }], folders: [] }, "'poe1' or 'poe2'"],
      [{ builds: [{ ...build, level: "9" }], folders: [] }, "expected 'level'"],
      [{ builds: [], folders: [{ modified: null }] }, "expected 'path'"],
    ];
    const invoke = vi.fn<Invoke>();
    const client = createBuildFileCommands(invoke);
    const errors = await Promise.all(
      answers.map(async ([answer, message]) => {
        invoke.mockResolvedValueOnce(answer);
        await expect(client.listSavedBuilds()).rejects.toThrow(message);
      }),
    );
    expect(errors).toHaveLength(answers.length);
  });
});

describe("shared item commands", () => {
  it("send the IDs and return the shared items", async () => {
    const items = [{ id: SHARED_ID, name: "Doom Bite", raw: "Rarity: RARE" }];
    const invoke = vi.fn<Invoke>().mockResolvedValue(items);
    const client = createBuildFileCommands(invoke);

    await expect(client.listSharedItems()).resolves.toStrictEqual(items);
    await client.shareItem(ITEM_ID);
    await client.shareItemText("Rarity: RARE");
    await client.deleteSharedItem(SHARED_ID);
    await expect(client.addSharedItem(SHARED_ID)).rejects.toThrow("add_shared_item");

    expect(invoke.mock.calls).toStrictEqual([
      ["list_shared_items"],
      ["share_item", { itemId: ITEM_ID }],
      ["share_item_text", { rawText: "Rarity: RARE" }],
      ["delete_shared_item", { id: SHARED_ID }],
      ["add_shared_item", { id: SHARED_ID }],
    ]);
  });
});

describe("external link commands", () => {
  it("send the URL to open", async () => {
    const invoke = vi.fn<Invoke>().mockResolvedValue(null);
    const client = createBuildFileCommands(invoke);

    await client.openExternalUrl("https://poe.ninja/builds/settlers");

    expect(invoke.mock.calls).toStrictEqual([
      ["open_external_url", { url: "https://poe.ninja/builds/settlers" }],
    ]);
  });
});
