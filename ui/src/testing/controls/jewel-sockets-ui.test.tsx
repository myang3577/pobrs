// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// The view has `null` for an empty socket.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import {
  POE1_XML,
  currentBuild,
  importBuild,
  loadData,
  nodePoint,
  openTab,
  renderApp,
} from "../test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import type { IpcClient } from "../../backend/types";
import { createMockClient } from "../../backend/mock-backend";

async function statOf(client: IpcClient, stat: string): Promise<number> {
  const build = await currentBuild(client);
  return build.stats[stat] ?? 0;
}

/** The item ID in the first jewel socket. */
async function socketedId(client: IpcClient): Promise<number | null | undefined> {
  const build = await currentBuild(client);
  return build.jewel_sockets[0]?.item_id;
}

async function jewelTitle(client: IpcClient, id: number): Promise<string> {
  const build = await currentBuild(client);
  return build.jewel_items.find((item) => item.id === id)?.title ?? "";
}

/** Opens the jewel popover of the socket with a right-click and picks the entry. */
async function chooseJewel(
  canvas: HTMLElement,
  point: { readonly clientX: number; readonly clientY: number },
  entry: string,
): Promise<void> {
  fireEvent.contextMenu(canvas, point);
  const popover = await screen.findByRole("complementary", { name: /^Jewel socket/u });
  fireEvent.click(within(popover).getByRole("button", { name: entry }));
}

describe("tree tab jewel sockets", () => {
  it("sockets, swaps, and unsockets a jewel with live stat updates", async () => {
    const client = await renderApp();
    await loadData("PoE 1");
    await importBuild(POE1_XML);
    openTab("Tree");
    const baseStr = await statOf(client, "Str");
    const baseArmour = await statOf(client, "Armour");

    const canvas = await screen.findByLabelText("Passive tree");
    const point = await nodePoint("socket");
    fireEvent.mouseDown(canvas, { ...point, button: 0 });
    fireEvent.mouseUp(canvas, { ...point, button: 0 });
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.allocated_nodes).toContain(8);
    });

    await chooseJewel(canvas, point, await jewelTitle(client, 10));
    await vi.waitFor(async () => {
      await expect(socketedId(client)).resolves.toBe(10);
    });
    await expect(statOf(client, "Str")).resolves.toBe(baseStr + 25);

    await chooseJewel(canvas, point, await jewelTitle(client, 11));
    await vi.waitFor(async () => {
      await expect(socketedId(client)).resolves.toBe(11);
    });
    await expect(statOf(client, "Str")).resolves.toBe(baseStr);
    await expect(statOf(client, "Armour")).resolves.toBe(baseArmour + 40);

    await chooseJewel(canvas, point, "Empty socket");
    await vi.waitFor(async () => {
      await expect(socketedId(client)).resolves.toBeNull();
    });
    await expect(statOf(client, "Armour")).resolves.toBe(baseArmour);
  });
});

describe("mock jewel radius annotations", () => {
  it("rings a radius jewel that an evaluated build sockets", async () => {
    const client = createMockClient();
    await client.loadGameData("poe1", "/data");
    await client.importBuild(POE1_XML, "new");
    await client.allocatePassiveNodes([5, 6, 7, 8], 0);
    const added = await client.addItem(
      "Rarity: UNIQUE\nLioneye's Fall\nViridian Jewel\nRadius: Medium\n+1 to Strength",
    );
    expect(added.evaluated).toBe(true);
    expect(added.tree_annotations.jewel_radii).toStrictEqual([]);
    const jewelId = Math.max(...added.jewel_items.map((item) => item.id));
    const socketed = await client.setTreeJewel(8, jewelId);
    const titles = added.jewel_items
      .filter((item) => item.id === jewelId)
      .map((item) => item.title);
    expect(socketed.tree_annotations.jewel_radii).toStrictEqual([
      {
        affected_nodes: [1, 2, 3, 4, 5, 6, 7],
        increased: false,
        inner_radius: 0,
        item_name: titles.join(""),
        outer_radius: 1440,
        socket_id: 8,
      },
    ]);
    expect(titles.join("")).toContain("Lioneye's Fall");
    const unsocketed = await client.setTreeJewel(8, null);
    expect(unsocketed.tree_annotations.jewel_radii).toStrictEqual([]);
  });
});
