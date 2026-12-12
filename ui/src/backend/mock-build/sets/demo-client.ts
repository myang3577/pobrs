// Set IDs and item IDs read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// The mock client is a mutable IpcClient object.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, IpcClient } from "../../types";
import { createMockClient } from "../../mock-backend";

const AMULET = "Rarity: RARE\nSet Two Amulet\nOnyx Amulet\n+20 to Strength";
const BELT = "Rarity: RARE\nSet Three Belt\nLeather Belt\n+10 to maximum Life";
/** The pool ID of the demo ring, equipped in Ring 1 of item set 1. */
const DOOM_BITE_ID = 1;

/** A mock client with PoE 1 data and the demo build, which has two sets of each kind. */
async function demoClient(): Promise<IpcClient> {
  const client = createMockClient();
  await client.loadGameData("poe1", "/mock/poe1");
  await client.importBuild('<PathOfBuilding><Build level="90"/></PathOfBuilding>', "new");
  return client;
}

function slots(build: BuildView): readonly string[] {
  return build.items.map((item) => item.slot);
}

function usedIn(build: BuildView, itemId: number): readonly number[] | undefined {
  return build.all_items.find((item) => item.id === itemId)?.used_in_sets;
}

/** Activates tree spec `specIndex` and returns its allocated nodes. */
async function specNodes(client: IpcClient, specIndex: number): Promise<readonly number[]> {
  const view = await client.setActiveSpec(specIndex);
  return view.allocated_nodes;
}

/** Equips the demo amulet in item set 2 and returns to item set 1. */
async function withAmuletInSet2(client: IpcClient): Promise<void> {
  await client.setActiveItemSet(2);
  await client.equipCustomItem("Amulet", AMULET);
  await client.setActiveItemSet(1);
}

export { AMULET, BELT, DOOM_BITE_ID, demoClient, slots, specNodes, usedIn, withAmuletInSet2 };
