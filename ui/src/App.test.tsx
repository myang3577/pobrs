// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// The canvas context and Tauri payloads use null.
/* oxlint-disable unicorn/no-null */

// Test helpers branch on the DOM state that they wait for.
/* oxlint-disable vitest/no-conditional-in-test */

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { App } from "./App";
import type { IpcClient } from "./backend/types";
import { createMockClient } from "./backend/mock-backend";
import { fitTransform } from "./tree/tree-geometry";

const POE1_XML = '<PathOfBuilding><Build level="90"/></PathOfBuilding>';
const POE2_XML = '<PathOfBuilding2><Build level="90"/></PathOfBuilding2>';
const TABS = ["Import", "Tree", "Skills", "Items", "Calcs", "Config", "Notes"];

beforeEach(() => {
  // Jsdom has no canvas. The tree view skips drawing without a context.
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(null);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

async function renderApp(): Promise<IpcClient> {
  const client = createMockClient();
  render(<App client={client} />);
  await screen.findByText("Game data: Not Loaded");
  return client;
}

function openTab(name: string): void {
  fireEvent.click(screen.getByRole("tab", { name }));
}

function submitImport(input: string): void {
  openTab("Import");
  fireEvent.change(screen.getByLabelText("Build share code or XML"), { target: { value: input } });
  fireEvent.click(screen.getByRole("button", { name: "Import" }));
}

async function importBuild(xml: string): Promise<void> {
  submitImport(xml);
  await screen.findByRole("status");
}

async function loadData(label: string): Promise<void> {
  openTab("Import");
  fireEvent.change(screen.getByLabelText(`${label} data directory`), {
    target: { value: "/data" },
  });
  fireEvent.click(screen.getByRole("button", { name: `Load ${label} data` }));
  await screen.findByText(`Loaded ${label} game data.`);
}

function pressed(name: string): string | null {
  return screen.getByRole("button", { name }).getAttribute("aria-pressed");
}

function calcNames(): string[] {
  return screen
    .getAllByRole("row")
    .slice(1)
    .map((row) => row.firstElementChild?.textContent ?? "");
}

describe("workbench", () => {
  it("switches between PoE 1 and PoE 2", async () => {
    await renderApp();
    expect(pressed("PoE 1")).toBe("true");

    fireEvent.click(screen.getByRole("button", { name: "PoE 2" }));
    await vi.waitFor(() => {
      expect(pressed("PoE 2")).toBe("true");
    });
    expect(pressed("PoE 1")).toBe("false");
  });

  it("imports a build and shows its badge", async () => {
    await renderApp();
    await importBuild(POE1_XML);

    expect(screen.getByRole("status").textContent).toContain("Imported PoE 1 Juggernaut");
    expect(screen.getByText("Marauder / Juggernaut · Lv 90")).toBeInstanceOf(HTMLElement);
    expect(screen.getByText(/Load game data for this game/u)).toBeInstanceOf(HTMLElement);
  });

  it("shows an error banner for invalid input", async () => {
    await renderApp();
    submitImport("x");
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("not build XML");
  });

  it("shows Spirit for PoE 2 only", async () => {
    await renderApp();
    await loadData("PoE 1");
    await loadData("PoE 2");

    await importBuild(POE1_XML);
    const sidebar = await screen.findByRole("complementary", { name: "Build stats" });
    await within(sidebar).findByText("Total DPS");
    expect(within(sidebar).queryByText("Spirit")).toBeNull();
    expect(within(sidebar).getByText("Spell Block Chance")).toBeInstanceOf(HTMLElement);

    await importBuild(POE2_XML);
    const spirit = await within(sidebar).findByText("Spirit");
    expect(spirit).toBeInstanceOf(HTMLElement);
    expect(within(sidebar).getByText("Spell Suppression Chance")).toBeInstanceOf(HTMLElement);
    expect(within(sidebar).queryByText("Spell Block Chance")).toBeNull();
  });

  it("formats sidebar stats and overcap", async () => {
    await renderApp();
    await loadData("PoE 1");
    await importBuild(POE1_XML);

    const fire = await screen.findByText("Fire Resistance");
    expect(fire.closest(".stat-row")?.textContent).toContain("75%(+12%)");
    expect(screen.getByText("Crit Multiplier").parentElement?.textContent).toContain("250%");
    expect(screen.getByText("Life").parentElement?.textContent).toContain("4,210");
  });

  it("hides the build of the other game", async () => {
    await renderApp();
    await importBuild(POE1_XML);
    fireEvent.click(screen.getByRole("button", { name: "PoE 2" }));
    await expect(screen.findByText("No PoE 2 build imported.")).resolves.toBeInstanceOf(
      HTMLElement,
    );
  });

  it("switches between all tabs", async () => {
    await renderApp();
    await importBuild(POE1_XML);

    for (const name of TABS) {
      openTab(name);
      expect(screen.getByRole("tab", { name }).getAttribute("aria-selected")).toBe("true");
      expect(screen.getByRole("region", { name })).toBeInstanceOf(HTMLElement);
    }
  });

  it("renders skills, items, config, and notes", async () => {
    await renderApp();
    await importBuild(POE1_XML);

    openTab("Skills");
    expect(screen.getByText("Melee Physical Damage")).toBeInstanceOf(HTMLElement);
    expect(screen.getByText("Slot: Weapon 1")).toBeInstanceOf(HTMLElement);
    openTab("Items");
    expect(screen.getByLabelText("Item text").textContent).toContain("+10 to Strength");
    openTab("Config");
    expect(screen.getByText("enemyIsBoss")).toBeInstanceOf(HTMLElement);
    openTab("Notes");
    expect(screen.getByText(/Passive points: 120/u)).toBeInstanceOf(HTMLElement);
  });

  it("filters and sorts the calcs table", async () => {
    await renderApp();
    await loadData("PoE 1");
    await importBuild(POE1_XML);
    openTab("Calcs");

    expect(calcNames()).toContain("Pathfinder");
    expect(calcNames()).toContain("MainSkillName");

    fireEvent.change(screen.getByLabelText("Search stats"), { target: { value: "resist" } });
    expect(calcNames()).toStrictEqual([
      "ChaosResist",
      "ColdResist",
      "FireResist",
      "FireResistOverCap",
      "LightningResist",
    ]);

    fireEvent.click(screen.getByRole("button", { name: "Name" }));
    expect(calcNames()[0]).toBe("LightningResist");
    fireEvent.click(screen.getByRole("button", { name: "Value" }));
    expect(calcNames()[0]).toBe("ChaosResist");
  });

  it("asks for game data before showing the tree", async () => {
    await renderApp();
    openTab("Tree");
    expect(screen.getByText(/Load game data for the active game/u)).toBeInstanceOf(HTMLElement);
  });

  it("shows a tooltip when hovering a tree node", async () => {
    await renderApp();
    await loadData("PoE 1");
    await importBuild(POE1_XML);
    openTab("Tree");
    const canvas = await screen.findByLabelText("Passive tree");
    expect(screen.getByText(/9 nodes · 4 allocated/u)).toBeInstanceOf(HTMLElement);

    // Without layout the canvas has the default 800x600 size.
    const mock = createMockClient();
    await mock.loadGameData("poe1", "/data");
    const graph = await mock.getTreeViewportData("poe1");
    const nodes = graph?.nodes ?? [];
    const view = fitTransform(nodes, { height: 600, width: 800 });
    const target = nodes.find((node) => node.kind === "notable");
    expect(target?.kind).toBe("notable");
    fireEvent.mouseMove(canvas, {
      clientX: (target?.x ?? 0) * view.scale + view.offsetX,
      clientY: (target?.y ?? 0) * view.scale + view.offsetY,
    });
    const tooltip = await screen.findByRole("tooltip");
    expect(tooltip.textContent).toContain("notable 4");

    fireEvent.mouseLeave(canvas);
    expect(screen.queryByRole("tooltip")).toBeNull();
  });

  it("counts tree search matches", async () => {
    await renderApp();
    await loadData("PoE 1");
    openTab("Tree");
    const search = await screen.findByLabelText("Search nodes");
    fireEvent.change(search, { target: { value: "keystone" } });
    expect(screen.getByText(/1 matches/u)).toBeInstanceOf(HTMLElement);
  });
});
