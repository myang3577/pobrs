// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// The canvas context and Tauri payloads use null.
/* oxlint-disable unicorn/no-null */

// Test helpers branch on the DOM state that they wait for.

import {
  POE1_XML,
  currentBuild,
  importBuild,
  loadData,
  nodePoint,
  openTab,
  renderApp,
  submitImport,
} from "./test-support";
import { calcRows, visibleCalcRows } from "../tabs/calcs/calc-rows";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { App } from "../App";
import { createElement } from "react";
import { createMockClient } from "../backend/mock-backend";

const POE2_XML = '<PathOfBuilding2><Build level="90"/></PathOfBuilding2>';
const TABS = ["Import", "Tree", "Skills", "Items", "Calcs", "Config", "Notes"];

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
    expect(fire.closest(".stat-row")?.textContent).toContain("75% (+12%)");
    expect(screen.getByText("Crit Multiplier").closest(".stat-row")?.textContent).toContain("250%");
    expect(screen.getByText("Life").closest(".stat-row")?.textContent).toContain("4,210");
  });

  it("starts a blank build of the other game on a game switch", async () => {
    await renderApp();
    await importBuild(POE1_XML);
    fireEvent.click(screen.getByRole("button", { name: "PoE 2" }));
    await expect(screen.findByText("Warrior · Lv 1")).resolves.toBeInstanceOf(HTMLElement);
  });

  it("guards a game switch when the build is dirty", async () => {
    const client = await renderApp();
    await importBuild(POE1_XML);
    openTab("Notes");
    fireEvent.change(screen.getByLabelText("Build notes"), { target: { value: "Edited" } });
    fireEvent.click(screen.getByRole("button", { name: "Save notes" }));
    await screen.findByText("Unsaved changes");
    const switchGame = vi.spyOn(client, "switchGame");

    fireEvent.click(screen.getByRole("button", { name: "PoE 2" }));
    const dialog = await screen.findByRole("dialog", { name: "Discard unsaved changes?" });
    fireEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
    expect(switchGame).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: "PoE 2" }));
    const again = await screen.findByRole("dialog", { name: "Discard unsaved changes?" });
    fireEvent.click(within(again).getByRole("button", { name: "Discard changes" }));
    await screen.findByText("Warrior · Lv 1");
    expect(switchGame).toHaveBeenCalledExactlyOnceWith("poe2");
  });

  it("opens on the Tree tab when game data is loaded", async () => {
    const client = createMockClient();
    await client.loadGameData("poe1", "/data");
    render(createElement(App, { client }));
    const tree = await screen.findByRole("tab", { name: "Tree" });
    await vi.waitFor(() => {
      expect(tree.getAttribute("aria-selected")).toBe("true");
    });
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
    expect(screen.getByLabelText<HTMLSelectElement>("Slot of Main").value).toBe("Weapon 1");
    openTab("Items");
    expect(screen.getByLabelText("Item text").textContent).toContain("+10 to Strength");
    openTab("Config");
    expect(screen.getByLabelText<HTMLSelectElement>("Enemy boss tier").value).toBe("Pinnacle");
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

    fireEvent.mouseMove(canvas, await nodePoint("notable"));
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

  it("sorts null calc values deterministically", async () => {
    const client = createMockClient();
    await client.importBuild(POE1_XML);
    const build = await currentBuild(client);
    const withNulls = { ...build, stats: { Alpha: null, Beta: 10, Gamma: null } };
    const asc = visibleCalcRows(calcRows(withNulls), "", { descending: false, key: "value" });
    expect(asc.map((row) => row.name)).toStrictEqual(["Alpha", "Gamma", "Beta"]);
  });

  it("updates app status even when getBuildView fails", async () => {
    const base = createMockClient();
    await base.loadGameData("poe1", "/data");
    const client = {
      ...base,
      getBuildView: vi.fn<() => Promise<undefined>>().mockRejectedValue(new Error("calc failed")),
    };
    render(createElement(App, { client }));
    await screen.findByText("Game data: Loaded");
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("calc failed");
  });

  it("shows the Mock Data badge on the mock backend only", async () => {
    const mock = createMockClient();
    const { unmount } = render(createElement(App, { client: mock }));
    const badge = await screen.findByText("Mock Data");
    expect(badge.getAttribute("title")).toContain("task dev:desktop");
    unmount();

    render(createElement(App, { client: { ...createMockClient(), isMock: false } }));
    await screen.findByText("Game data: Not Loaded");
    expect(screen.queryByText("Mock Data")).toBeNull();
  });

  it("prefills the data directory form with the remembered path", async () => {
    const base = createMockClient();
    const status = await base.getAppStatus();
    const client = {
      ...base,
      getAppStatus: vi
        .fn<() => Promise<typeof status>>()
        .mockResolvedValue({ ...status, poe2_data_dir: "/remembered/poe2" }),
    };
    render(createElement(App, { client }));
    await screen.findByText("Game data: Not Loaded");
    const poe2 = await screen.findByDisplayValue("/remembered/poe2");
    expect(poe2).toBe(screen.getByLabelText("PoE 2 data directory"));
    expect(screen.getByLabelText("PoE 1 data directory")).toHaveProperty("value", "");

    fireEvent.change(poe2, { target: { value: "/typed" } });
    expect(poe2).toHaveProperty("value", "/typed");
  });

  it("shows why a remembered data directory did not load at startup", async () => {
    const base = createMockClient();
    const status = await base.getAppStatus();
    const restoreErrors = [{ dir: "/moved", game: "poe1" as const, message: "no such file" }];
    const client = {
      ...base,
      getAppStatus: vi
        .fn<() => Promise<typeof status>>()
        .mockResolvedValue({ ...status, poe1_data_dir: "/moved", restore_errors: restoreErrors }),
    };
    render(createElement(App, { client }));
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("PoE 1 data directory did not load: no such file");
    expect(screen.getAllByRole("alert")).toHaveLength(1);
  });

  it("remembers a loaded directory in the mock status", async () => {
    const client = createMockClient();
    const before = await client.getAppStatus();
    const after = await client.loadGameData("poe1", " /data ");
    expect([before.poe1_data_dir, after.poe1_data_dir]).toStrictEqual([null, "/data"]);
  });
});
