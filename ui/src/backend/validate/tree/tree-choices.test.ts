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

const CHOICES = {
  connected_classes: ["Witch"],
  level_auto: true,
  node_notes: { "4": "Take first" },
  node_overrides: [],
  path_attribute: "strength",
  secondary_ascendancy: 5,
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
    await client.setNodeNote(4, "Take first");
    await client.setNodeVariant({ effectId: 20_051, mode: 1, nodeId: 635, path: [2, 635] });
    expect(invoke.mock.calls).toStrictEqual([
      ["make_tree_choice", { choice: { effect_id: 101, kind: "mastery", node_id: 10 } }],
      ["make_tree_choice", { choice: { item_id: 3, kind: "jewel", node_id: 7 } }],
      ["make_tree_choice", { choice: { item_id: null, kind: "jewel", node_id: 7 } }],
      [
        "make_tree_choice",
        { choice: { attribute: "dexterity", kind: "node_attribute", node_id: 7 } },
      ],
      ["make_tree_choice", { choice: { attribute: "intelligence", kind: "path_attribute" } }],
      ["make_tree_choice", { choice: { kind: "node_note", node_id: 4, text: "Take first" } }],
      [
        "make_tree_choice",
        {
          choice: {
            effect_id: 20_051,
            kind: "node_variant",
            node_id: 635,
            path: [2, 635],
            weapon_set: 1,
          },
        },
      ],
    ]);
  });

  it("sends the tattoo, class, and bloodline with their kind", async () => {
    const invoke = installInvoke(await createMockClient().newBuild("poe1"));
    const client = createIpcClient();
    await client.setNodeTattoo(8, "Acrobatics");
    await client.setNodeTattoo(8, null);
    await client.removeAllTattoos();
    await client.changeClass({
      ascendancyName: "Occultist",
      className: "Witch",
      connect: true,
      nodeId: 9,
    });
    await client.setSecondaryAscendancy(5, null);
    expect(invoke.mock.calls).toStrictEqual([
      ["make_tree_choice", { choice: { kind: "tattoo", name: "Acrobatics", node_id: 8 } }],
      ["make_tree_choice", { choice: { kind: "tattoo", name: null, node_id: 8 } }],
      ["make_tree_choice", { choice: { kind: "remove_all_tattoos" } }],
      [
        "make_tree_choice",
        {
          choice: {
            ascendancy_name: "Occultist",
            class_name: "Witch",
            connect: true,
            kind: "class",
            node_id: 9,
          },
        },
      ],
      ["make_tree_choice", { choice: { id: 5, kind: "secondary_ascendancy", node_id: null } }],
    ]);
  });

  it("previews a mastery effect and a tattoo as a choice", async () => {
    const invoke = installInvoke({ allocated: true, deltas: [], node_id: 10, removed_nodes: [] });
    await createIpcClient().previewMasteryEffect(10, 101);
    await createIpcClient().previewNodeTattoo(10, "Acrobatics");
    expect(invoke.mock.calls).toStrictEqual([
      ["preview_tree_choice", { choice: { effect_id: 101, kind: "mastery", node_id: 10 } }],
      ["preview_tree_choice", { choice: { kind: "tattoo", name: "Acrobatics", node_id: 10 } }],
    ]);
  });
});

describe(parseTreeChoices, () => {
  it("reads the node overrides and the path attribute", () => {
    const view = { ...CHOICES, node_overrides: [OVERRIDE] };
    expect(parseTreeChoices(view, "view")).toStrictEqual(view);
    const variant = { ...OVERRIDE, name: "Brinerot", variant_effect_id: 20_051 };
    const options = { ...CHOICES, node_overrides: [variant], path_attribute: "cost_efficiency" };
    expect(parseTreeChoices(options, "view")).toStrictEqual(options);
  });

  it("rejects an unknown attribute and an override without stats", () => {
    expect(() => parseTreeChoices({ ...CHOICES, path_attribute: "luck" }, "view")).toThrow(
      "path_attribute",
    );
    expect(() =>
      parseTreeChoices({ ...CHOICES, node_overrides: [{ ...OVERRIDE, stats: 1 }] }, "view"),
    ).toThrow("stats");
    expect(() => parseTreeChoices({ ...CHOICES, node_notes: { "4": 1 } }, "view")).toThrow(
      "node_notes.4",
    );
  });
});
