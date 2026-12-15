// Node IDs and levels read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import {
  POE2_XML,
  currentBuild,
  findHeader,
  importBuild,
  loadData,
  nodePoint,
  openTab,
  renderApp,
  renderLoadedPoe1,
} from "../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import type { IpcClient } from "../../backend/types";

const ALLOCATED = [1, 2, 3, 4];
const START_ONLY = [1];

function chooseClass(name: string): void {
  fireEvent.change(screen.getByLabelText("Character class"), { target: { value: name } });
}

function dialog(): HTMLElement {
  return screen.getByRole("dialog", { name: "Class Change" });
}

function answer(name: string): void {
  fireEvent.click(within(dialog()).getByRole("button", { name }));
}

async function expectNodes(client: IpcClient, nodes: readonly number[]): Promise<void> {
  await vi.waitFor(async () => {
    const build = await currentBuild(client);
    expect(build.allocated_nodes).toStrictEqual(nodes);
  });
}

describe("class change", () => {
  it("asks before a class change drops the allocated nodes", async () => {
    const client = await renderLoadedPoe1();
    chooseClass("Witch");
    expect(dialog().textContent).toContain("Changing class to Witch will reset your passive tree.");
    answer("Cancel");
    expect(screen.queryByRole("dialog")).toBeNull();
    await findHeader({ ascendancy: "Juggernaut", className: "Marauder", level: 90 });

    chooseClass("Witch");
    answer("Continue");
    await findHeader({ className: "Witch", level: 90 });
    await expectNodes(client, START_ONLY);

    // Without allocated nodes there is no question.
    chooseClass("Templar");
    await findHeader({ className: "Templar", level: 90 });
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("keeps the nodes when the user connects the path", async () => {
    const client = await renderLoadedPoe1();
    chooseClass("Witch");
    answer("Connect Path");
    expect(screen.queryByRole("dialog")).toBeNull();
    await findHeader({ className: "Witch", level: 90 });
    await expectNodes(client, ALLOCATED);
  });

  it("changes the ascendancy of the same class without a question", async () => {
    await renderLoadedPoe1();
    fireEvent.change(screen.getByLabelText("Ascendancy"), { target: { value: "Berserker" } });
    expect(screen.queryByRole("dialog")).toBeNull();
    await findHeader({ ascendancy: "Berserker", className: "Marauder", level: 90 });
  });

  it("selects the ascendancy of a clicked tree node with its class", async () => {
    const client = await renderLoadedPoe1();
    const changeClass = vi.spyOn(client, "changeClass");
    chooseClass("Witch");
    answer("Connect Path");
    await findHeader({ className: "Witch", level: 90 });

    // Node 9 is a Juggernaut node.
    openTab("Tree");
    const canvas = await screen.findByLabelText("Passive tree");
    const point = await nodePoint("mastery");
    fireEvent.mouseDown(canvas, point);
    fireEvent.mouseUp(canvas, point);
    expect(dialog().textContent).toContain("Changing class to Marauder");
    answer("Continue");
    await findHeader({ ascendancy: "Juggernaut", className: "Marauder", level: 90 });
    expect(changeClass).toHaveBeenLastCalledWith({
      ascendancyName: "Juggernaut",
      className: "Marauder",
      connect: false,
      nodeId: 9,
    });
  });
});

describe("bloodline and class ordering", () => {
  it("lists classes alphabetically in both PoE 1 and PoE 2", async () => {
    await renderLoadedPoe1();
    const poe1Select = screen.getByLabelText<HTMLSelectElement>("Character class");
    expect([...poe1Select.options].map((option) => option.text)).toStrictEqual([
      "Duelist",
      "Marauder",
      "Ranger",
      "Scion",
      "Shadow",
      "Templar",
      "Witch",
    ]);

    await loadData("PoE 2");
    await importBuild(POE2_XML);
    const poe2Select = screen.getByLabelText<HTMLSelectElement>("Character class");
    expect([...poe2Select.options].map((option) => option.text)).toStrictEqual([
      "Druid",
      "Huntress",
      "Mercenary",
      "Monk",
      "Ranger",
      "Sorceress",
      "Warrior",
      "Witch",
    ]);
  });

  it("lists the bloodlines of the tree with None, disables when empty in PoE 1, and omits in PoE 2", async () => {
    const client = await renderLoadedPoe1();
    const select = await screen.findByLabelText<HTMLSelectElement>("Bloodline");
    expect(select.disabled).toBe(false);
    expect([...select.options].map((option) => option.text)).toStrictEqual([
      "None",
      "Oshabi Bloodline",
    ]);
    fireEvent.change(select, { target: { value: "5" } });
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.secondary_ascendancy).toBe(5);
    });
    expect(select.value).toBe("5");

    // In PoE 2, the secondary ascendancy dropdown is omitted.
    fireEvent.click(screen.getByRole("button", { name: "PoE 2" }));
    const confirm = await screen.findByRole("dialog", { name: "Save changes" });
    fireEvent.click(within(confirm).getByRole("button", { name: "Don't Save" }));
    await screen.findByRole("button", { name: "PoE 2", pressed: true });
    expect(screen.queryByLabelText("Bloodline")).toBeNull();
  });

  it("keeps PoE 1 bloodline visible and disabled when no tree bloodlines are loaded", async () => {
    await renderApp();
    const select = screen.getByLabelText<HTMLSelectElement>("Bloodline");
    expect(select.disabled).toBe(true);
    expect([...select.options].map((option) => option.text)).toStrictEqual(["None"]);
  });
});

describe("level", () => {
  it("places Auto/Manual before Level and shows the Experience multiplier tooltip", async () => {
    await renderLoadedPoe1();
    const mode = screen.getByRole("button", { name: "Automatic level" });
    const label = screen.getByText("Level");
    const level = screen.getByLabelText<HTMLInputElement>("Character level");
    expect(Boolean(mode.compareDocumentPosition(label) & Node.DOCUMENT_POSITION_FOLLOWING)).toBe(
      true,
    );
    expect(Boolean(label.compareDocumentPosition(level) & Node.DOCUMENT_POSITION_FOLLOWING)).toBe(
      true,
    );
    expect(level.title).toContain("Experience multiplier:");
    expect(level.title).toContain("83 (Tier 16):");
  });

  it("follows the allocated points in the automatic mode until the user edits it", async () => {
    const client = await renderLoadedPoe1();
    const mode = screen.getByRole("button", { name: "Automatic level" });
    expect(mode.textContent).toBe("Manual");
    fireEvent.click(mode);
    await findHeader({ ascendancy: "Juggernaut", className: "Marauder", level: 4 });
    expect(mode.textContent).toBe("Auto");

    const after = await client.togglePassiveNode(5, 0);
    expect(after.level).toBe(5);
    // The Life at level 5 with 5 nodes.
    expect(after.stats["Life"]).toBe(3200);
    fireEvent.change(screen.getByLabelText("Ascendancy"), { target: { value: "Berserker" } });
    await findHeader({ ascendancy: "Berserker", className: "Marauder", level: 5 });

    const level = screen.getByLabelText<HTMLInputElement>("Character level");
    fireEvent.change(level, { target: { value: "70" } });
    fireEvent.blur(level);
    await vi.waitFor(() => {
      expect(mode.textContent).toBe("Manual");
    });
    await findHeader({ ascendancy: "Berserker", className: "Marauder", level: 70 });
  });
});
