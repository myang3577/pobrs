// The bodies are payloads and their expected commands. Tauri payloads use null for Option::None.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

import { afterEach, describe, expect, it, vi } from "vitest";
import { createIpcClient } from "../../ipc";
import { createMockClient } from "../../mock-backend";
import { parseTreeChoices } from "./tree-choices";

const OVERRIDE = {
  active_effect_image: null,
  icon: "plusstrength.dds",
  name: "Strength",
  node_id: 7,
  stats: ["+5 to Strength"],
};

afterEach(() => {
  Reflect.deleteProperty(globalThis, "__TAURI_INTERNALS__");
});

function installInvoke(response: unknown): ReturnType<typeof vi.fn> {
  const invoke = vi.fn<() => Promise<unknown>>();
  invoke.mockResolvedValue(response);
  Object.assign(globalThis, { __TAURI_INTERNALS__: { invoke } });
  return invoke;
}

describe("tree choice commands", () => {
  it("sends each choice with its kind", async () => {
    const invoke = installInvoke(await createMockClient().newBuild("poe2"));
    const client = createIpcClient();
    await client.setMasteryEffect(10, 101);
    await client.setTreeJewel(7, 3);
    await client.setTreeJewel(7, null);
    await client.setNodeAttribute(7, "dexterity");
    await client.setPathAttribute("intelligence");
    expect(invoke.mock.calls).toStrictEqual([
      ["make_tree_choice", { choice: { effect_id: 101, kind: "mastery", node_id: 10 } }],
      ["make_tree_choice", { choice: { item_id: 3, kind: "jewel", node_id: 7 } }],
      ["make_tree_choice", { choice: { item_id: null, kind: "jewel", node_id: 7 } }],
      [
        "make_tree_choice",
        { choice: { attribute: "dexterity", kind: "node_attribute", node_id: 7 } },
      ],
      ["make_tree_choice", { choice: { attribute: "intelligence", kind: "path_attribute" } }],
    ]);
  });

  it("previews a mastery effect as a choice", async () => {
    const invoke = installInvoke({ allocated: true, deltas: [], node_id: 10, removed_nodes: [] });
    await createIpcClient().previewMasteryEffect(10, 101);
    expect(invoke.mock.calls).toStrictEqual([
      ["preview_tree_choice", { choice: { effect_id: 101, kind: "mastery", node_id: 10 } }],
    ]);
  });
});

describe(parseTreeChoices, () => {
  it("reads the node overrides and the path attribute", () => {
    const view = { node_overrides: [OVERRIDE], path_attribute: "strength" };
    expect(parseTreeChoices(view, "view")).toStrictEqual(view);
  });

  it("rejects an unknown attribute and an override without stats", () => {
    expect(() => parseTreeChoices({ node_overrides: [], path_attribute: "luck" }, "view")).toThrow(
      "path_attribute",
    );
    expect(() =>
      parseTreeChoices(
        { node_overrides: [{ ...OVERRIDE, stats: 1 }], path_attribute: "strength" },
        "view",
      ),
    ).toThrow("stats");
  });
});
