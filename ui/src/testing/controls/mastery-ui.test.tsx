// Tree nodes outside an ascendancy have a null ascendancy name, as the IPC payload has.
/* oxlint-disable unicorn/no-null */

// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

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
  submitImport,
} from "../test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { App } from "../../App";
import { MasterySelector } from "../../tree/overlay/MasterySelector";
import type { TreeNodeView } from "../../backend/types";
import { createElement } from "react";
import { createMockClient } from "../../backend/mock-backend";

const POPUP_NAME = "mastery 9";
const MASTERY_NODE = 9;

const MASTERY_VIEW: TreeNodeView = {
  ascendancy: false,
  ascendancy_name: null,
  granted_skills: [],
  id: MASTERY_NODE,
  kind: "mastery",
  mastery_effects: [
    { id: 901, stats: ["Repeated line", "Repeated line"], unsupported_lines: [] },
    { id: 902, stats: ["+30 to Strength"], unsupported_lines: [] },
  ],
  name: "Mastery",
  stats: [],
  unsupported_lines: [],
  x: 0,
  y: 0,
};

async function waitForStat(label: string, expected: string): Promise<void> {
  await vi.waitFor(() => {
    const text = screen.getByText(`${label}:`).closest(".stat-row")?.textContent ?? "";
    expect(text).toContain(expected);
  });
}

type Point = Awaited<ReturnType<typeof nodePoint>>;

function leftClick(canvas: HTMLElement, point: Point): void {
  fireEvent.mouseDown(canvas, { ...point, button: 0 });
  fireEvent.mouseUp(canvas, { ...point, button: 0 });
}

function popup(): HTMLElement | null {
  return screen.queryByRole("dialog", { name: POPUP_NAME });
}

async function allocatedNodes(
  client: Awaited<ReturnType<typeof renderApp>>,
): Promise<readonly number[]> {
  const build = await currentBuild(client);
  return build.allocated_nodes;
}

/** Opens the popup with a left click on the unallocated mastery and chooses +30 to Strength. */
async function allocateStrength(canvas: HTMLElement, point: Point): Promise<void> {
  leftClick(canvas, point);
  const opened = await screen.findByRole("dialog", { name: POPUP_NAME });
  fireEvent.click(within(opened).getByRole("button", { name: "+30 to Strength" }));
  await waitForStat("Strength", "250");
}

async function openTree(): Promise<{
  client: Awaited<ReturnType<typeof renderApp>>;
  canvas: HTMLElement;
  masteryPoint: Point;
}> {
  const client = await renderApp();
  await loadData("PoE 1");
  await importBuild(POE1_XML);
  openTab("Tree");
  const canvas = await screen.findByLabelText("Passive tree");
  const masteryPoint = await nodePoint("mastery");
  return { canvas, client, masteryPoint };
}

describe("passive tree mastery popup", () => {
  it("allocates an unallocated mastery with the chosen effect and switches it on a right click", async () => {
    const { canvas, client, masteryPoint } = await openTree();
    await waitForStat("Total Life", "4,210");

    leftClick(canvas, masteryPoint);
    const opened = await screen.findByRole("dialog", { name: POPUP_NAME });
    await expect(allocatedNodes(client)).resolves.not.toContain(MASTERY_NODE);
    fireEvent.click(within(opened).getByRole("button", { name: "+50 to maximum Life" }));
    await waitForStat("Total Life", "4,270");
    expect(popup()).toBeNull();
    const withLife = await currentBuild(client);
    expect(withLife.allocated_nodes).toContain(MASTERY_NODE);
    expect(withLife.mastery_effects["9"]).toBe(901);

    fireEvent.contextMenu(canvas, masteryPoint);
    const reopened = await screen.findByRole("dialog", { name: POPUP_NAME });
    fireEvent.click(within(reopened).getByRole("button", { name: "+30 to Strength" }));
    await waitForStat("Strength", "250");
    const withStrength = await currentBuild(client);
    expect(withStrength.mastery_effects["9"]).toBe(902);
  });

  it("leaves the mastery unallocated on Cancel and unallocates it on a left click", async () => {
    const { canvas, client, masteryPoint } = await openTree();
    leftClick(canvas, masteryPoint);
    const opened = await screen.findByRole("dialog", { name: POPUP_NAME });
    expect(within(opened).queryByRole("button", { name: "Close" })).toBeNull();
    fireEvent.click(within(opened).getByRole("button", { name: "Cancel" }));
    expect(popup()).toBeNull();
    await expect(allocatedNodes(client)).resolves.not.toContain(MASTERY_NODE);

    await allocateStrength(canvas, masteryPoint);
    leftClick(canvas, masteryPoint);
    await waitForStat("Strength", "220");
    await expect(allocatedNodes(client)).resolves.not.toContain(MASTERY_NODE);
    expect(popup()).toBeNull();
  });

  it("closes the popup on Escape, on an Undo that unallocates the mastery, and on a new build", async () => {
    const { canvas, masteryPoint } = await openTree();
    leftClick(canvas, masteryPoint);
    await screen.findByRole("dialog", { name: POPUP_NAME });
    fireEvent.keyDown(document, { key: "Escape" });
    expect(popup()).toBeNull();

    await allocateStrength(canvas, masteryPoint);
    // The first Undo removes the effect and keeps the popup; the second one unallocates the
    // Mastery and closes it.
    fireEvent.contextMenu(canvas, masteryPoint);
    await screen.findByRole("dialog", { name: POPUP_NAME });
    fireEvent.click(screen.getByRole("button", { name: "Undo" }));
    await waitForStat("Strength", "220");
    expect(popup()).toBeInstanceOf(HTMLElement);
    fireEvent.click(screen.getByRole("button", { name: "Undo" }));
    await vi.waitFor(() => {
      expect(popup()).toBeNull();
    });

    fireEvent.click(screen.getByRole("button", { name: "Redo" }));
    await waitForStat("Total Life", "4,220");
    expect(popup()).toBeNull();

    fireEvent.contextMenu(canvas, masteryPoint);
    await screen.findByRole("dialog", { name: POPUP_NAME });
    await submitImport(
      '<PathOfBuilding><Build level="80" className="Marauder"/><Tree activeSpec="1"><Spec classId="1" nodes="1,2,3,5,9"/></Tree></PathOfBuilding>',
    );
    fireEvent.click(await screen.findByRole("button", { name: "Don't Save" }));
    // As upstream, the import of a calculated build opens the Tree tab.
    await vi.waitFor(() => {
      expect(screen.getByRole("tab", { name: "Tree" }).getAttribute("aria-selected")).toBe("true");
    });
    expect(popup()).toBeNull();
  });

  it("sets no effect when the allocation of the mastery fails", async () => {
    const client = createMockClient();
    const toggleSpy = vi
      .spyOn(client, "togglePassiveNode")
      .mockRejectedValueOnce(new Error("allocation rejected"));
    const effectSpy = vi.spyOn(client, "setMasteryEffect");
    render(createElement(App, { client }));
    await screen.findByText("Game data: Not Loaded");
    await loadData("PoE 1");
    await importBuild(POE1_XML);
    openTab("Tree");

    const canvas = await screen.findByLabelText("Passive tree");
    leftClick(canvas, await nodePoint("mastery"));
    fireEvent.click(
      within(await screen.findByRole("dialog", { name: POPUP_NAME })).getByRole("button", {
        name: "+30 to Strength",
      }),
    );
    await vi.waitFor(() => {
      expect(toggleSpy.mock.calls).toStrictEqual([[MASTERY_NODE, 0]]);
    });
    await screen.findByRole("alert");
    expect(effectSpy).not.toHaveBeenCalled();
  });

  it("joins the stat lines of an effect and hides the effects of other masteries", () => {
    const errorSpy = vi.spyOn(console, "error").mockImplementation(() => {
      // Suppress console noise if React warns.
    });
    const props = {
      activeEffectId: undefined,
      allocated: true,
      node: MASTERY_VIEW,
      onClose: vi.fn<() => void>(),
      onSelectEffect: vi.fn<() => void>(),
    };
    const { rerender } = render(createElement(MasterySelector, { ...props, takenEffectIds: [] }));
    expect(screen.getByRole("dialog", { name: "Mastery" }).textContent).toContain(
      "Repeated line / Repeated line",
    );
    expect(screen.getByRole("button", { name: "+30 to Strength" })).toBeInstanceOf(HTMLElement);
    rerender(createElement(MasterySelector, { ...props, takenEffectIds: [902] }));
    expect(screen.queryByRole("button", { name: "+30 to Strength" })).toBeNull();
    rerender(createElement(MasterySelector, { ...props, takenEffectIds: [901, 902] }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(errorSpy).not.toHaveBeenCalled();
  });

  it("evaluates previewMasteryEffect in the mock backend without mutating build state", async () => {
    const client = createMockClient();
    await client.loadGameData("poe1", "/mock/poe1");
    await client.importBuild(POE1_XML, "new");
    await client.togglePassiveNode(9, 0);
    const before = await currentBuild(client);
    expect(before.mastery_effects["9"]).toBeUndefined();

    const preview = await client.previewMasteryEffect(9, 901);
    expect(preview.node_id).toBe(9);
    expect(preview.deltas).toContainEqual({
      after: 4270,
      before: 4220,
      delta: 50,
      improved: true,
      line: "+50 Total Life",
      stat: "Life",
    });

    const after = await currentBuild(client);
    expect(after.mastery_effects["9"]).toBeUndefined();
    expect(after.stats["Life"]).toBe(before.stats["Life"]);
  });
});
