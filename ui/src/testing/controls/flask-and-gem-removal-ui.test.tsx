// Test bodies read as one sequence of user steps.

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import {
  POE1_XML,
  POE2_XML,
  currentBuild,
  importBuild,
  loadData,
  openTab,
  renderApp,
} from "../test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import type { IpcClient } from "../../backend/types";

async function openLoaded(tab: string): Promise<IpcClient> {
  const client = await renderApp();
  await loadData("PoE 1");
  await importBuild(POE1_XML);
  openTab(tab);
  return client;
}

async function equipTestFlask(): Promise<void> {
  fireEvent.change(screen.getByLabelText("Item slot"), { target: { value: "Flask 1" } });
  fireEvent.change(screen.getByLabelText("Custom item text"), {
    target: {
      value:
        "Rarity: MAGIC\nAmple Granite Flask\nGranite Flask\n+1500 to Armour\n+25% to Fire Resistance",
    },
  });
  fireEvent.click(screen.getByRole("button", { name: "Equip" }));
  await vi.waitFor(() => {
    expect(screen.getByLabelText<HTMLInputElement>("Activate Flask 1").disabled).toBe(false);
  });
}

async function equipTestCharm(): Promise<IpcClient> {
  const client = await renderApp();
  await loadData("PoE 2");
  await importBuild(POE2_XML);
  openTab("Items");
  fireEvent.change(screen.getByLabelText("Item slot"), { target: { value: "Charm 1" } });
  fireEvent.change(screen.getByLabelText("Custom item text"), {
    target: { value: "Rarity: MAGIC\nThawing Charm\n+20% to Cold Resistance" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Equip" }));
  await vi.waitFor(() => {
    expect(screen.getByLabelText<HTMLInputElement>("Activate Charm 1").disabled).toBe(false);
  });
  return client;
}

function sidebarArmourRow(): string | undefined {
  const sidebar = screen.getByRole("complementary");
  return within(sidebar).getByText("Armour").closest(".stat-row")?.textContent;
}

describe("flask toggles and gem removal", () => {
  it("removes an individual gem via Remove button and supports undo/redo", async () => {
    const client = await openLoaded("Skills");
    const before = await currentBuild(client);
    expect(before.skills[0]?.gems.map((gem) => gem.name_spec)).toStrictEqual([
      "Cleave",
      "Melee Physical Damage",
    ]);

    fireEvent.click(screen.getByRole("button", { name: "Remove gem Melee Physical Damage" }));
    await vi.waitFor(async () => {
      const after = await currentBuild(client);
      expect(after.skills[0]?.gems.map((gem) => gem.name_spec)).toStrictEqual(["Cleave"]);
    });

    await client.undoBuild();
    await vi.waitFor(async () => {
      const restored = await currentBuild(client);
      expect(restored.skills[0]?.gems.map((gem) => gem.name_spec)).toStrictEqual([
        "Cleave",
        "Melee Physical Damage",
      ]);
    });

    await client.redoBuild();
    await vi.waitFor(async () => {
      const redone = await currentBuild(client);
      expect(redone.skills[0]?.gems.map((gem) => gem.name_spec)).toStrictEqual(["Cleave"]);
    });
  });

  it("toggles equipped flasks in ItemsTab and updates sidebar stats live", async () => {
    await openLoaded("Items");
    expect(screen.queryByRole("checkbox", { name: "Activate Ring 1" })).toBeNull();
    await equipTestFlask();

    const itemsToggle = screen.getByLabelText<HTMLInputElement>("Activate Flask 1");
    expect(itemsToggle.checked).toBe(true);
    expect(sidebarArmourRow()).toContain("16,700");

    fireEvent.click(itemsToggle);
    await vi.waitFor(() => {
      expect(screen.getByLabelText<HTMLInputElement>("Activate Flask 1").checked).toBe(false);
    });
    expect(sidebarArmourRow()).toContain("15,200");
  });

  it("toggles equipped flasks from Sidebar and supports undo", async () => {
    await openLoaded("Items");
    await equipTestFlask();

    const sidebarToggle = screen.getByLabelText<HTMLInputElement>("Toggle Flask 1");
    expect(sidebarToggle.checked).toBe(true);

    fireEvent.click(sidebarToggle);
    await vi.waitFor(() => {
      expect(screen.getByLabelText<HTMLInputElement>("Toggle Flask 1").checked).toBe(false);
      expect(screen.getByLabelText<HTMLInputElement>("Activate Flask 1").checked).toBe(false);
    });
    expect(sidebarArmourRow()).toContain("15,200");

    fireEvent.click(screen.getByRole("button", { name: "Undo" }));
    await vi.waitFor(() => {
      expect(screen.getByLabelText<HTMLInputElement>("Toggle Flask 1").checked).toBe(true);
    });
  });

  it("rejects invalid flask slot or gem removal cleanly in mock backend", async () => {
    const client = await openLoaded("Items");
    await expect(client.toggleFlask("Ring 1")).rejects.toThrow("not a flask slot");
    await expect(client.toggleFlask("Tincture 1")).rejects.toThrow("not a flask slot");
    await expect(client.toggleFlask("Charm 1")).rejects.toThrow("not a flask slot");
    await expect(client.toggleFlask("Flask 2")).rejects.toThrow("not found");
    await expect(client.removeGem(0, 99)).rejects.toThrow("not found");
  });

  it("toggles PoE 2 Charm 1 in ItemsTab and Sidebar while rejecting Flask 3", async () => {
    const client = await equipTestCharm();

    expect(screen.getByRole("region", { name: "Active Flasks & Charms" })).toBeInstanceOf(
      HTMLElement,
    );
    const itemsToggle = screen.getByLabelText<HTMLInputElement>("Activate Charm 1");
    expect(itemsToggle.checked).toBe(true);
    fireEvent.click(itemsToggle);
    await vi.waitFor(() => {
      expect(screen.getByLabelText<HTMLInputElement>("Activate Charm 1").checked).toBe(false);
      expect(screen.getByLabelText<HTMLInputElement>("Toggle Charm 1").checked).toBe(false);
    });

    await expect(client.toggleFlask("Flask 3")).rejects.toThrow("not a flask slot");
  });
});
