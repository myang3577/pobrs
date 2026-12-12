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
import { fireEvent, render, screen } from "@testing-library/react";
import type { IpcClient } from "../../backend/types";
import { JewelSockets } from "../../tree/overlay/tools/JewelSockets";
import { createElement } from "react";
import { createMockClient } from "../../backend/mock-backend";

type SetJewel = (nodeId: number, itemId: number | null) => void;

const ITEMS = [
  { id: 10, raw: "", title: "Brood Eye — Cobalt Jewel" },
  { id: 11, raw: "", title: "Doom Glint — Crimson Jewel" },
];

const SOCKET = { item_id: null, item_title: null, node_id: 8, node_name: "Small Jewel Socket" };

async function statOf(client: IpcClient, stat: string): Promise<number> {
  const build = await currentBuild(client);
  return build.stats[stat] ?? 0;
}

/** The item ID in the first jewel socket. */
async function socketedId(client: IpcClient): Promise<number | null | undefined> {
  const build = await currentBuild(client);
  return build.jewel_sockets[0]?.item_id;
}

function optionNames(select: HTMLElement): (string | null)[] {
  return [...select.querySelectorAll("option")].map((option) => option.textContent);
}

describe("jewel sockets panel", () => {
  it("lists (Empty) and the jewels of the build for each socket", () => {
    render(
      createElement(JewelSockets, {
        items: ITEMS,
        onSetJewel: vi.fn<SetJewel>(),
        sockets: [SOCKET],
      }),
    );
    const select = screen.getByRole("combobox", { name: "Jewel in Small Jewel Socket #8" });
    expect(optionNames(select)).toStrictEqual([
      "(Empty)",
      "Brood Eye — Cobalt Jewel",
      "Doom Glint — Crimson Jewel",
    ]);
  });

  it("keeps a socketed item that is not in the jewel list", () => {
    const socket = { ...SOCKET, item_id: 42, item_title: "Odd Item" };
    render(
      createElement(JewelSockets, {
        items: ITEMS,
        onSetJewel: vi.fn<SetJewel>(),
        sockets: [socket],
      }),
    );
    const select = screen.getByRole("combobox");
    expect(select).toHaveProperty("value", "42");
    expect(optionNames(select)).toContain("Odd Item");
  });

  it("reports the chosen item, or null for (Empty)", () => {
    const onSetJewel = vi.fn<SetJewel>();
    const socket = { ...SOCKET, item_id: 10, item_title: "Brood Eye — Cobalt Jewel" };
    render(createElement(JewelSockets, { items: ITEMS, onSetJewel, sockets: [socket] }));
    const select = screen.getByRole("combobox");
    fireEvent.change(select, { target: { value: "11" } });
    fireEvent.change(select, { target: { value: "" } });
    expect(onSetJewel.mock.calls).toStrictEqual([
      [8, 11],
      [8, null],
    ]);
  });

  it("shows a hint when no jewel socket is allocated", () => {
    render(
      createElement(JewelSockets, { items: ITEMS, onSetJewel: vi.fn<SetJewel>(), sockets: [] }),
    );
    expect(screen.getByText(/Allocate a jewel socket/u)).toBeInstanceOf(HTMLElement);
    expect(screen.queryByRole("combobox")).toBeNull();
  });
});

describe("tree tab jewel sockets", () => {
  it("sockets, swaps, and unsockets a jewel with live stat updates", async () => {
    const client = await renderApp();
    await loadData("PoE 1");
    await importBuild(POE1_XML);
    openTab("Tree");
    expect(screen.getByText(/Allocate a jewel socket/u)).toBeInstanceOf(HTMLElement);
    const baseStr = await statOf(client, "Str");
    const baseArmour = await statOf(client, "Armour");

    const canvas = await screen.findByLabelText("Passive tree");
    const point = await nodePoint("socket");
    fireEvent.mouseDown(canvas, { ...point, button: 0 });
    fireEvent.mouseUp(canvas, { ...point, button: 0 });
    const select = await screen.findByRole("combobox", { name: /^Jewel in socket \d+ #\d+$/u });

    fireEvent.change(select, { target: { value: "10" } });
    await vi.waitFor(async () => {
      await expect(socketedId(client)).resolves.toBe(10);
    });
    await expect(statOf(client, "Str")).resolves.toBe(baseStr + 25);

    fireEvent.change(select, { target: { value: "11" } });
    await vi.waitFor(async () => {
      await expect(socketedId(client)).resolves.toBe(11);
    });
    await expect(statOf(client, "Str")).resolves.toBe(baseStr);
    await expect(statOf(client, "Armour")).resolves.toBe(baseArmour + 40);

    fireEvent.change(select, { target: { value: "" } });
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
