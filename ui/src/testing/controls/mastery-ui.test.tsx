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
} from "../test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";

const PANEL_NAME = "Mastery effects for mastery 9";

async function waitForStat(label: string, expected: string): Promise<void> {
  await vi.waitFor(() => {
    const text = screen.getByText(label).parentElement?.textContent ?? "";
    expect(text).toContain(expected);
  });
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
  fireEvent.mouseDown(canvas, { ...masteryPoint, button: 0 });
  fireEvent.mouseUp(canvas, { ...masteryPoint, button: 0 });
  const panel = await screen.findByRole("complementary", { name: PANEL_NAME });
  return { canvas, client, masteryPoint, panel };
}

describe("passive tree mastery effect selector", () => {
  it("selects and switches mastery effects with live stat updates", async () => {
    const { client, panel } = await openMasteryPanel();
    await waitForStat("Life", "4,220");

    fireEvent.click(within(panel).getByRole("button", { name: "+50 to maximum Life" }));
    await waitForStat("Life", "4,270");
    const withLife = await currentBuild(client);
    expect(withLife.mastery_effects["9"]).toBe(901);

    fireEvent.click(within(panel).getByRole("button", { name: "+30 to Strength" }));
    await waitForStat("Life", "4,220");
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
});
