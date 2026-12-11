// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Node IDs and geometry values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import {
  POE2_XML,
  currentBuild,
  importBuild,
  loadData,
  openTab,
  renderApp,
} from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import type { IpcClient } from "../../../backend/types";
import { fitTransform } from "../../tree-geometry";

/** The demo node whose attribute the user chooses. The demo build does not allocate it. */
const ATTRIBUTE_NODE = 7;
const KEYSTONE_NODE = 6;

interface Pointer {
  readonly clientX: number;
  readonly clientY: number;
}

async function pointOf(client: IpcClient, id: number): Promise<Pointer> {
  const graph = await client.getTreeViewportData("poe2");
  const nodes = graph?.nodes ?? [];
  const view = fitTransform(nodes, { height: 600, width: 800 });
  const node = nodes.find((entry) => entry.id === id);
  return {
    clientX: (node?.x ?? 0) * view.scale + view.offsetX,
    clientY: (node?.y ?? 0) * view.scale + view.offsetY,
  };
}

async function openPoe2Tree(): Promise<{
  readonly canvas: HTMLElement;
  readonly client: IpcClient;
  readonly node: Pointer;
}> {
  const client = await renderApp();
  fireEvent.click(screen.getByRole("button", { name: "PoE 2" }));
  await loadData("PoE 2");
  await importBuild(POE2_XML);
  openTab("Tree");
  const canvas = await screen.findByLabelText("Passive tree");
  return { canvas, client, node: await pointOf(client, ATTRIBUTE_NODE) };
}

function click(canvas: HTMLElement, point: Pointer): void {
  fireEvent.mouseDown(canvas, point);
  fireEvent.mouseUp(canvas, point);
}

/** The name of the attribute node in the build, or `undefined` without a choice. */
async function chosenName(client: IpcClient): Promise<string | undefined> {
  const build = await currentBuild(client);
  return build.node_overrides.find((entry) => entry.node_id === ATTRIBUTE_NODE)?.name;
}

async function expectChosen(client: IpcClient, name: string): Promise<void> {
  await vi.waitFor(async () => {
    await expect(chosenName(client)).resolves.toBe(name);
  });
}

async function expectNoChoice(client: IpcClient): Promise<void> {
  await vi.waitFor(async () => {
    await expect(chosenName(client)).resolves.toBeUndefined();
  });
}

async function expectAllocated(client: IpcClient, allocated: boolean): Promise<void> {
  await vi.waitFor(async () => {
    const build = await currentBuild(client);
    expect(build.allocated_nodes.includes(ATTRIBUTE_NODE)).toBe(allocated);
  });
}

describe("poe 2 attribute nodes", () => {
  it("asks for the attribute, shows it on the node, and undoes the choice", async () => {
    const { canvas, client, node } = await openPoe2Tree();
    fireEvent.mouseMove(canvas, node);
    expect(screen.getByRole("tooltip").textContent).toContain("+5 to any Attribute");

    click(canvas, node);
    const picker = screen.getByRole("complementary", { name: "Choose attribute" });
    await expectAllocated(client, false);
    fireEvent.click(within(picker).getByRole("button", { name: "Dexterity" }));
    await expectChosen(client, "Dexterity");
    await expectAllocated(client, true);
    expect(screen.queryByRole("complementary", { name: "Choose attribute" })).toBeNull();
    fireEvent.mouseMove(canvas, node);
    await vi.waitFor(() => {
      expect(screen.getByRole("tooltip").textContent).toContain("+5 to Dexterity");
    });

    fireEvent.click(screen.getByRole("button", { name: "Undo" }));
    await expectAllocated(client, false);
    await expectNoChoice(client);
  });

  it("closes the picker on Escape without an allocation", async () => {
    const { canvas, client, node } = await openPoe2Tree();
    click(canvas, node);
    fireEvent.keyDown(canvas, { key: "Escape" });
    expect(screen.queryByRole("complementary", { name: "Choose attribute" })).toBeNull();
    await expectAllocated(client, false);
  });

  it("allocates and switches with a held key, and unallocates with a plain click", async () => {
    const { canvas, client, node } = await openPoe2Tree();
    fireEvent.keyDown(document.body, { code: "KeyI", key: "i" });
    click(canvas, node);
    fireEvent.keyUp(document.body, { code: "KeyI", key: "i" });
    await expectChosen(client, "Intelligence");
    expect(screen.queryByRole("complementary", { name: "Choose attribute" })).toBeNull();

    fireEvent.keyDown(document.body, { code: "Digit3", key: "3" });
    click(canvas, node);
    fireEvent.keyUp(document.body, { code: "Digit3", key: "3" });
    await expectChosen(client, "Dexterity");
    await expectAllocated(client, true);

    click(canvas, node);
    await expectAllocated(client, false);
    await expectNoChoice(client);
  });

  it("allocates with the last attribute on a right click and then goes to the next one", async () => {
    const { canvas, client, node } = await openPoe2Tree();
    fireEvent.contextMenu(canvas, node);
    await expectChosen(client, "Strength");
    fireEvent.contextMenu(canvas, node);
    await expectChosen(client, "Dexterity");
    fireEvent.contextMenu(canvas, node);
    await expectChosen(client, "Intelligence");
    fireEvent.contextMenu(canvas, node);
    await expectChosen(client, "Strength");
    expect(screen.queryByRole("complementary", { name: "Choose attribute" })).toBeNull();
  });

  it("remembers the attribute of a key held on another node", async () => {
    const { canvas, client } = await openPoe2Tree();
    fireEvent.keyDown(document.body, { code: "KeyD", key: "d" });
    click(canvas, await pointOf(client, KEYSTONE_NODE));
    fireEvent.keyUp(document.body, { code: "KeyD", key: "d" });
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.allocated_nodes).toContain(KEYSTONE_NODE);
      expect(build.path_attribute).toBe("dexterity");
    });
    fireEvent.contextMenu(canvas, await pointOf(client, ATTRIBUTE_NODE));
    await expectChosen(client, "Dexterity");
  });
});
