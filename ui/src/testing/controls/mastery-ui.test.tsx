// Tree nodes outside an ascendancy have a null ascendancy name, as the IPC payload has.
/* oxlint-disable unicorn/no-null */

// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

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
import { createElement } from "react";
import { createMockClient } from "../../backend/mock-backend";

const PANEL_NAME = "Mastery effects for mastery 9";

async function waitForStat(label: string, expected: string): Promise<void> {
  await vi.waitFor(() => {
    // The tree Power selector also has stat options.
    const text =
      screen.getByText(label, { ignore: "option" }).closest(".stat-row")?.textContent ?? "";
    expect(text).toContain(expected);
  });
}

async function clickCanvasPoint(
  canvas: HTMLElement,
  point: { readonly clientX: number; readonly clientY: number },
): Promise<HTMLElement> {
  fireEvent.mouseDown(canvas, { ...point, button: 0 });
  fireEvent.mouseUp(canvas, { ...point, button: 0 });
  return screen.findByRole("complementary", { name: PANEL_NAME });
}

async function openMasteryPanel(): Promise<{
  client: Awaited<ReturnType<typeof renderApp>>;
  canvas: HTMLElement;
  masteryPoint: { clientX: number; clientY: number };
  panel: HTMLElement;
}> {
  const client = await renderApp();
  await loadData("PoE 1");
  await importBuild(POE1_XML);
  openTab("Tree");
  const canvas = await screen.findByLabelText("Passive tree");
  const masteryPoint = await nodePoint("mastery");
  const panel = await clickCanvasPoint(canvas, masteryPoint);
  return { canvas, client, masteryPoint, panel };
}

describe("passive tree mastery effect selector", () => {
  it("selects and switches mastery effects with live stat updates", async () => {
    const { client, panel } = await openMasteryPanel();
    await waitForStat("Total Life", "4,220");

    fireEvent.click(within(panel).getByRole("button", { name: "+50 to maximum Life" }));
    await waitForStat("Total Life", "4,270");
    const withLife = await currentBuild(client);
    expect(withLife.mastery_effects["9"]).toBe(901);

    fireEvent.click(within(panel).getByRole("button", { name: "+30 to Strength" }));
    await waitForStat("Total Life", "4,220");
    await waitForStat("Strength", "250");
    const withStr = await currentBuild(client);
    expect(withStr.mastery_effects["9"]).toBe(902);
  });

  it("reopens an allocated mastery, clears and undoes effects, and unallocates", async () => {
    const { canvas, client, masteryPoint, panel } = await openMasteryPanel();
    fireEvent.click(within(panel).getByRole("button", { name: "+30 to Strength" }));
    await waitForStat("Strength", "250");

    fireEvent.click(within(panel).getByRole("button", { name: "Close" }));
    expect(screen.queryByRole("complementary", { name: PANEL_NAME })).toBeNull();
    fireEvent.mouseDown(canvas, { ...masteryPoint, button: 0 });
    fireEvent.mouseUp(canvas, { ...masteryPoint, button: 0 });
    const reopened = await screen.findByRole("complementary", { name: PANEL_NAME });

    fireEvent.click(within(reopened).getByRole("button", { name: "Clear effect" }));
    await waitForStat("Strength", "220");
    const cleared = await currentBuild(client);
    expect(cleared.mastery_effects["9"]).toBeUndefined();

    fireEvent.click(screen.getByRole("button", { name: "Undo" }));
    await waitForStat("Strength", "250");

    fireEvent.click(within(reopened).getByRole("button", { name: "Unallocate mastery" }));
    await waitForStat("Strength", "220");
    const unallocated = await currentBuild(client);
    expect(unallocated.allocated_nodes).not.toContain(9);
  });

  it("closes MasterySelector on Escape and keeps it closed across Undo/Redo and build replacement", async () => {
    const { canvas, masteryPoint } = await openMasteryPanel();

    fireEvent.keyDown(document, { key: "Escape" });
    expect(screen.queryByRole("complementary", { name: PANEL_NAME })).toBeNull();

    // Reopen, then Undo unallocates node 9; Redo must not reopen the panel unexpectedly.
    await clickCanvasPoint(canvas, masteryPoint);

    fireEvent.click(screen.getByRole("button", { name: "Undo" }));
    await vi.waitFor(() => {
      expect(screen.queryByRole("complementary", { name: PANEL_NAME })).toBeNull();
    });
    fireEvent.click(screen.getByRole("button", { name: "Redo" }));
    await waitForStat("Total Life", "4,220");
    expect(screen.queryByRole("complementary", { name: PANEL_NAME })).toBeNull();

    // Open again, then import a build allocating mastery 9: buildGeneration closes it.
    await clickCanvasPoint(canvas, masteryPoint);

    await submitImport(
      '<PathOfBuilding><Build level="80" className="Marauder"/><Tree activeSpec="1"><Spec classId="1" nodes="1,2,3,5,9"/></Tree></PathOfBuilding>',
    );
    fireEvent.click(await screen.findByRole("button", { name: "Don't Save" }));
    // As upstream, the import of a calculated build opens the Tree tab.
    await vi.waitFor(() => {
      expect(screen.getByRole("tab", { name: "Tree" }).getAttribute("aria-selected")).toBe("true");
    });
    expect(screen.queryByRole("complementary", { name: PANEL_NAME })).toBeNull();
  });

  it("does not open MasterySelector when allocating an unallocated mastery fails", async () => {
    const client = createMockClient();
    const toggleSpy = vi
      .spyOn(client, "togglePassiveNode")
      .mockRejectedValueOnce(new Error("allocation rejected"));
    render(createElement(App, { client }));
    await screen.findByText("Game data: Not Loaded");
    await loadData("PoE 1");
    await importBuild(POE1_XML);
    openTab("Tree");

    const canvas = await screen.findByLabelText("Passive tree");
    const masteryPoint = await nodePoint("mastery");
    fireEvent.mouseDown(canvas, { ...masteryPoint, button: 0 });
    fireEvent.mouseUp(canvas, { ...masteryPoint, button: 0 });

    await vi.waitFor(() => {
      expect(toggleSpy.mock.calls).toStrictEqual([[9, 0]]);
    });
    await screen.findByRole("alert");
    expect(screen.queryByRole("complementary", { name: PANEL_NAME })).toBeNull();
  });

  it("renders duplicate stat lines inside a mastery effect without key errors", () => {
    const errorSpy = vi.spyOn(console, "error").mockImplementation(() => {
      // Suppress console noise if React warns.
    });
    render(
      createElement(MasterySelector, {
        activeEffectId: undefined,
        node: {
          ascendancy: false,
          ascendancy_name: null,
          granted_skills: [],
          id: 9,
          kind: "mastery",
          mastery_effects: [
            { id: 901, stats: ["Repeated line", "Repeated line"], unsupported_lines: [] },
          ],
          name: "Mastery",
          stats: [],
          unsupported_lines: [],
          x: 0,
          y: 0,
        },
        onClose: vi.fn<() => void>(),
        onSelectEffect: vi.fn<() => void>(),
        onUnallocate: vi.fn<() => void>(),
      }),
    );
    expect(screen.getAllByText("Repeated line")).toHaveLength(2);
    expect(errorSpy).not.toHaveBeenCalled();
  });

  it("ignores Escape that a dialog handles but closes on Escape elsewhere", () => {
    const onClose = vi.fn<() => void>();
    render(
      createElement(MasterySelector, {
        activeEffectId: undefined,
        node: {
          ascendancy: false,
          ascendancy_name: null,
          granted_skills: [],
          id: 9,
          kind: "mastery",
          mastery_effects: [],
          name: "Mastery",
          stats: [],
          unsupported_lines: [],
          x: 0,
          y: 0,
        },
        onClose,
        onSelectEffect: vi.fn<() => void>(),
        onUnallocate: vi.fn<() => void>(),
      }),
    );
    const dialog = document.createElement("div");
    dialog.setAttribute("role", "dialog");
    const inside = document.createElement("button");
    dialog.append(inside);
    document.body.append(dialog);

    fireEvent.keyDown(inside, { key: "Escape" });
    expect(onClose).not.toHaveBeenCalled();

    const prevented = new KeyboardEvent("keydown", {
      bubbles: true,
      cancelable: true,
      key: "Escape",
    });
    prevented.preventDefault();
    document.body.dispatchEvent(prevented);
    expect(onClose).not.toHaveBeenCalled();

    dialog.remove();
    fireEvent.keyDown(document.body, { key: "Escape" });
    expect(onClose).toHaveBeenCalledWith();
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
