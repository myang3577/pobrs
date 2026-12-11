// Node IDs and levels read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import {
  currentBuild,
  findHeader,
  nodePoint,
  openTab,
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

describe("bloodline", () => {
  it("lists the bloodlines of the tree without the legacy ones", async () => {
    const client = await renderLoadedPoe1();
    const select = await screen.findByLabelText<HTMLSelectElement>("Bloodline");
    expect([...select.options].map((option) => option.text)).toStrictEqual([
      "No bloodline",
      "Oshabi Bloodline",
    ]);
    fireEvent.change(select, { target: { value: "5" } });
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.secondary_ascendancy).toBe(5);
    });
    expect(select.value).toBe("5");
  });
});

describe("level", () => {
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
