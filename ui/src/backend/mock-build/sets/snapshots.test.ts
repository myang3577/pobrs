// Set IDs, node IDs, and item IDs read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// The mock client is a mutable IpcClient object.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Set inputs and jewel sockets use null like the Rust commands.
/* oxlint-disable unicorn/no-null */

import { AMULET, BELT, DOOM_BITE_ID, demoClient, slots, specNodes, usedIn } from "./demo-client";
import type { BuildView, IpcClient } from "../../types";
import { describe, expect, it } from "vitest";
import { saveItemText } from "../../../testing/fixtures/display-item";

/** The pool ID of the demo Cobalt Jewel. */
const BROOD_EYE_ID = 10;
/** The only jewel socket of the demo tree. */
const JEWEL_SOCKET_NODE = 8;

function enemyLevel(build: BuildView): string | undefined {
  return build.config.find((entry) => entry.name === "enemyLevel")?.value;
}

function maxItemId(build: BuildView): number {
  return Math.max(...build.all_items.map((item) => item.id));
}

/** Sockets the demo jewel in tree spec 1 and switches to tree spec 2. */
async function socketBroodEyeInSpec1(client: IpcClient): Promise<void> {
  await client.allocatePassiveNodes([JEWEL_SOCKET_NODE], 0);
  await client.setTreeJewel(JEWEL_SOCKET_NODE, BROOD_EYE_ID);
  await client.setActiveSpec(2);
}

function socketOf(build: BuildView): BuildView["jewel_sockets"][number] | undefined {
  return build.jewel_sockets.find((socket) => socket.node_id === JEWEL_SOCKET_NODE);
}

describe("switch sets", () => {
  it("keeps independent items per item set", async () => {
    const client = await demoClient();
    expect(slots(await client.setActiveItemSet(2))).toStrictEqual([]);
    await client.equipCustomItem("Amulet", AMULET);
    expect(slots(await client.setActiveItemSet(1))).toStrictEqual(["Ring 1"]);
    expect(slots(await client.setActiveItemSet(2))).toStrictEqual(["Amulet"]);
  });

  it("keeps independent groups per skill set", async () => {
    const client = await demoClient();
    await client.setActiveSkillSet(2);
    await client.addSkillGroup("Bossing", "Body Armour");
    const set1 = await client.setActiveSkillSet(1);
    expect(set1.skills.some((group) => group.label === "Main")).toBe(true);
    const set2 = await client.setActiveSkillSet(2);
    expect(set2.skills.map((group) => group.label)).toStrictEqual(["Bossing"]);
  });

  it("keeps independent allocations per tree spec", async () => {
    const client = await demoClient();
    await expect(specNodes(client, 2)).resolves.toStrictEqual([1]);
    await client.allocatePassiveNodes([2], 0);
    await expect(specNodes(client, 1)).resolves.toStrictEqual([1, 2, 3, 4]);
    await expect(specNodes(client, 2)).resolves.toStrictEqual([1, 2]);
  });

  it("keeps independent values per config set", async () => {
    const client = await demoClient();
    await client.setActiveConfigSet(2);
    await client.setConfigInput("enemyLevel", { type: "number", value: 99 });
    expect(enemyLevel(await client.setActiveConfigSet(1))).toBe("84");
    expect(enemyLevel(await client.setActiveConfigSet(2))).toBe("99");
  });
});

describe("item set snapshots share the item pool", () => {
  it("shows a pool item edit in an inactive item set", async () => {
    const client = await demoClient();
    await client.setActiveItemSet(2);
    await client.equipPoolItem(DOOM_BITE_ID, "Ring 1");
    await client.setActiveItemSet(1);
    await saveItemText(
      client,
      DOOM_BITE_ID,
      "Rarity: RARE\nDoom Bite\nSteel Ring\n+99 to Strength",
    );
    const set2 = await client.setActiveItemSet(2);
    expect(set2.items.map((item) => item.raw)).toStrictEqual([
      "Rarity: RARE\nDoom Bite\nSteel Ring\n+99 to Strength",
    ]);
    expect(usedIn(set2, DOOM_BITE_ID)).toStrictEqual([1, 2]);
  });

  it("drops a deleted pool item from inactive item sets, also when its ID is reused", async () => {
    const client = await demoClient();
    const beltId = maxItemId(await client.addItem(BELT));
    await client.setActiveItemSet(2);
    await client.equipPoolItem(beltId, "Belt");
    await client.setActiveItemSet(1);
    await client.deleteItem(beltId);
    expect(maxItemId(await client.addItem(AMULET))).toBe(beltId);
    const set2 = await client.setActiveItemSet(2);
    expect({ items: set2.items, usedIn: usedIn(set2, beltId) }).toStrictEqual({
      items: [],
      usedIn: [],
    });
  });
});

describe("tree spec snapshots share the jewel pool", () => {
  it("refreshes the jewel title of an inactive spec after a jewel edit", async () => {
    const client = await demoClient();
    await socketBroodEyeInSpec1(client);
    await saveItemText(
      client,
      BROOD_EYE_ID,
      "Rarity: RARE\nBrood Gaze\nCobalt Jewel\n+30 to Strength",
    );
    const spec1 = await client.setActiveSpec(1);
    expect(socketOf(spec1)).toMatchObject({
      item_id: BROOD_EYE_ID,
      item_title: "Brood Gaze — Cobalt Jewel",
    });
  });

  it("clears an inactive spec socket when its item stops being a jewel", async () => {
    const client = await demoClient();
    await socketBroodEyeInSpec1(client);
    await saveItemText(client, BROOD_EYE_ID, "Rarity: RARE\nBrood Eye\nOnyx Amulet");
    const spec1 = await client.setActiveSpec(1);
    expect(socketOf(spec1)).toMatchObject({ item_id: null, item_title: null });
  });

  it("clears an inactive spec socket after the jewel is deleted", async () => {
    const client = await demoClient();
    await socketBroodEyeInSpec1(client);
    await client.deleteItem(BROOD_EYE_ID);
    const spec1 = await client.setActiveSpec(1);
    expect(socketOf(spec1)).toMatchObject({ item_id: null, item_title: null });
  });
});
