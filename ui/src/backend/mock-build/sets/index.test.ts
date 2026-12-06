// Set IDs and node IDs read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Set inputs and jewel sockets use null like the Rust commands.
/* oxlint-disable unicorn/no-null */

import {
  BELT,
  DOOM_BITE_ID,
  demoClient,
  slots,
  specNodes,
  usedIn,
  withAmuletInSet2,
} from "./demo-client";
import { describe, expect, it } from "vitest";

describe("create and duplicate sets", () => {
  it("activates an empty item set and keeps the previous set", async () => {
    const client = await demoClient();
    const created = await client.createSet("item_set", "Bossing", true);
    expect({ active: created.active_item_set, slots: slots(created) }).toStrictEqual({
      active: 3,
      slots: [],
    });
    expect(slots(await client.setActiveItemSet(1))).toStrictEqual(["Ring 1"]);
  });

  it("activates an empty tree spec and keeps the previous spec", async () => {
    const client = await demoClient();
    const created = await client.createSet("tree_spec", null, true);
    expect({ active: created.active_spec, nodes: created.allocated_nodes }).toStrictEqual({
      active: 3,
      nodes: [1],
    });
    await expect(specNodes(client, 1)).resolves.toStrictEqual([1, 2, 3, 4]);
  });

  it("duplicates the active item set without activating it", async () => {
    const client = await demoClient();
    const view = await client.duplicateSet({
      activate: false,
      kind: "item_set",
      setId: 1,
      title: null,
    });
    expect({ active: view.active_item_set, usedIn: usedIn(view, DOOM_BITE_ID) }).toStrictEqual({
      active: 1,
      usedIn: [1, 3],
    });
    expect(view.item_sets.at(-1)?.title).toBe("Default (Copy)");
    expect(slots(await client.setActiveItemSet(3))).toStrictEqual(["Ring 1"]);
  });

  it("duplicates the active item set and activates the copy", async () => {
    const client = await demoClient();
    const view = await client.duplicateSet({
      activate: true,
      kind: "item_set",
      setId: 1,
      title: "Copy",
    });
    expect({
      active: view.active_item_set,
      slots: slots(view),
      usedIn: usedIn(view, DOOM_BITE_ID),
    }).toStrictEqual({ active: 3, slots: ["Ring 1"], usedIn: [1, 3] });
    expect(slots(await client.setActiveItemSet(1))).toStrictEqual(["Ring 1"]);
  });

  it("duplicates an inactive item set without activating it", async () => {
    const client = await demoClient();
    await withAmuletInSet2(client);
    const view = await client.duplicateSet({
      activate: false,
      kind: "item_set",
      setId: 2,
      title: null,
    });
    expect({ active: view.active_item_set, slots: slots(view) }).toStrictEqual({
      active: 1,
      slots: ["Ring 1"],
    });
    expect(slots(await client.setActiveItemSet(3))).toStrictEqual(["Amulet"]);
  });

  it("duplicates an inactive item set and activates the copy", async () => {
    const client = await demoClient();
    await withAmuletInSet2(client);
    const view = await client.duplicateSet({
      activate: true,
      kind: "item_set",
      setId: 2,
      title: null,
    });
    expect({ active: view.active_item_set, slots: slots(view) }).toStrictEqual({
      active: 3,
      slots: ["Amulet"],
    });
    expect(slots(await client.setActiveItemSet(2))).toStrictEqual(["Amulet"]);
  });
});

describe("rename and delete sets", () => {
  it("renames an inactive item set and keeps its snapshot", async () => {
    const client = await demoClient();
    await withAmuletInSet2(client);
    const renamed = await client.renameSet("item_set", 2, "  Swap  ");
    expect(renamed.item_sets.map((set) => set.title)).toStrictEqual(["Default", "Swap"]);
    expect(slots(await client.setActiveItemSet(2))).toStrictEqual(["Amulet"]);
  });

  it("restores the previous item set after deleting the active set", async () => {
    const client = await demoClient();
    await withAmuletInSet2(client);
    await client.createSet("item_set", null, true);
    await client.equipCustomItem("Belt", BELT);
    const view = await client.deleteSet("item_set", 3);
    expect({ active: view.active_item_set, slots: slots(view) }).toStrictEqual({
      active: 2,
      slots: ["Amulet"],
    });
    expect(view.all_items.some((item) => item.title.startsWith("Set Three Belt"))).toBe(true);
    expect(slots(await client.setActiveItemSet(1))).toStrictEqual(["Ring 1"]);
  });

  it("deletes active tree spec 1 and shifts the later specs down", async () => {
    const client = await demoClient();
    await client.setActiveSpec(2);
    await client.allocatePassiveNodes([2], 0);
    await client.createSet("tree_spec", null, false);
    await client.setActiveSpec(1);
    const view = await client.deleteSet("tree_spec", 1);
    expect({
      active: view.active_spec,
      nodes: view.allocated_nodes,
      specs: view.tree_specs.map((spec) => spec.id),
    }).toStrictEqual({ active: 1, nodes: [1, 2], specs: [1, 2] });
    await expect(specNodes(client, 2)).resolves.toStrictEqual([1]);
  });

  it("deletes a tree spec below the active spec and keeps the active content", async () => {
    const client = await demoClient();
    await client.setActiveSpec(2);
    await client.allocatePassiveNodes([2], 0);
    await client.createSet("tree_spec", null, true);
    await client.allocatePassiveNodes([5], 0);
    const active = await specNodes(client, 3);
    const view = await client.deleteSet("tree_spec", 1);
    expect({ active: view.active_spec, nodes: view.allocated_nodes }).toStrictEqual({
      active: 2,
      nodes: active,
    });
    await expect(specNodes(client, 1)).resolves.toStrictEqual([1, 2]);
  });
});

describe("set snapshots across export and history", () => {
  it("keeps inactive set snapshots across export and import", async () => {
    const client = await demoClient();
    await withAmuletInSet2(client);
    await client.setActiveSpec(2);
    await client.allocatePassiveNodes([2], 0);
    await client.setActiveSpec(1);
    const exported = await client.exportBuild();
    await client.newBuild("poe1");
    await client.importBuild(exported.share_code);
    expect(slots(await client.setActiveItemSet(2))).toStrictEqual(["Amulet"]);
    await expect(specNodes(client, 2)).resolves.toStrictEqual([1, 2]);
  });

  it("undoes and redoes an item set switch", async () => {
    const client = await demoClient();
    await withAmuletInSet2(client);
    await client.setActiveItemSet(2);
    const undone = await client.undoBuild();
    expect({ active: undone.active_item_set, slots: slots(undone) }).toStrictEqual({
      active: 1,
      slots: ["Ring 1"],
    });
    const redone = await client.redoBuild();
    expect({ active: redone.active_item_set, slots: slots(redone) }).toStrictEqual({
      active: 2,
      slots: ["Amulet"],
    });
    expect(slots(await client.setActiveItemSet(1))).toStrictEqual(["Ring 1"]);
  });
});
