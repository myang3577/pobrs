// Null mirrors the Rust `Option` values of the IPC payload.
/* oxlint-disable unicorn/no-null */

// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import {
  POE1_XML,
  currentBuild,
  findHeader,
  importBuild,
  loadData,
  nodePoint,
  openTab,
  renderApp,
  submitImport,
} from "./test-support";
import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { App } from "../App";
import type { IpcClient } from "../backend/types";
import { createElement } from "react";
import { createMockClient } from "../backend/mock-backend";

const POE2_XML = '<PathOfBuilding2><Build level="90"/></PathOfBuilding2>';

async function selectGroupSlot(label: string, slot: string): Promise<void> {
  if (slot === "") {
    return;
  }
  fireEvent.change(screen.getByLabelText(`Slot of ${label}`), { target: { value: slot } });
  await vi.waitFor(() => {
    expect(screen.getByLabelText<HTMLSelectElement>(`Slot of ${label}`).value).toBe(slot);
  });
}

/** Opens the Skills tab and adds a group with the label and slot. An empty slot adds none. */
async function addGroupInSkillsTab(label: string, slot: string): Promise<void> {
  openTab("Skills");
  fireEvent.click(screen.getByRole("button", { name: "New" }));
  const labelInput = await screen.findByLabelText("Label of <No active skills>");
  fireEvent.change(labelInput, { target: { value: label } });
  fireEvent.blur(labelInput);
  await screen.findByLabelText(`Enable skill group ${label}`);
  await selectGroupSlot(label, slot);
}

async function imbuedSupportOfGroup(
  client: IpcClient,
  label: string,
): Promise<string | null | undefined> {
  const build = await currentBuild(client);
  return build.skills.find((group) => group.label === label)?.imbued_support;
}

async function openLoadedBuild(xml = POE1_XML): Promise<Awaited<ReturnType<typeof renderApp>>> {
  const client = await renderApp();
  await loadData("PoE 1");
  await loadData("PoE 2");
  await importBuild(xml);
  return client;
}

describe("workbench items, skills, header, and tree polish", () => {
  it("edits character level, class, and ascendancy from the top bar", async () => {
    const client = await openLoadedBuild();

    const level = screen.getByLabelText<HTMLInputElement>("Character level");
    fireEvent.change(level, { target: { value: "95" } });
    fireEvent.blur(level);
    await screen.findByText("Unsaved changes");
    await findHeader({ ascendancy: "Juggernaut", className: "Marauder", level: 95 });

    fireEvent.change(screen.getByLabelText("Character class"), { target: { value: "Witch" } });
    fireEvent.click(await screen.findByRole("button", { name: "Continue" }));
    await findHeader({ className: "Witch", level: 95 });

    fireEvent.change(screen.getByLabelText("Ascendancy"), { target: { value: "Occultist" } });
    await findHeader({ ascendancy: "Occultist", className: "Witch", level: 95 });
    const edited = await currentBuild(client);
    expect(edited.level).toBe(95);

    await submitImport(POE2_XML);
    fireEvent.click(await screen.findByRole("button", { name: "Don't Save" }));
    await screen.findByRole("button", { name: "PoE 2", pressed: true });
    fireEvent.change(screen.getByLabelText("Character class"), { target: { value: "Monk" } });
    fireEvent.click(await screen.findByRole("button", { name: "Continue" }));
    await findHeader({ className: "Monk", level: 90 });
    fireEvent.change(screen.getByLabelText("Ascendancy"), { target: { value: "Invoker" } });
    await findHeader({ ascendancy: "Invoker", className: "Monk", level: 90 });
  });

  it("equips custom items and unequips slots on the Items tab", async () => {
    const client = await openLoadedBuild();
    openTab("Items");

    fireEvent.change(screen.getByLabelText("Item slot"), { target: { value: "Belt" } });
    fireEvent.change(screen.getByLabelText("Custom item text"), {
      target: { value: "Rarity: RARE\nTitan Sash\nHeavy Belt\n+90 to maximum Life" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Equip" }));

    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.items.some((item) => item.slot === "Belt")).toBe(true);
    });
    await vi.waitFor(() => {
      expect(screen.getByLabelText("Item text").textContent).toContain("Titan Sash");
    });
    expect(screen.getByText("Total Life:").closest(".stat-row")?.textContent).toContain("4,300");

    fireEvent.click(screen.getByRole("button", { name: "Unequip Belt" }));
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.items.some((item) => item.slot === "Belt")).toBe(false);
    });
    await vi.waitFor(() => {
      expect(screen.getByText("Total Life:").closest(".stat-row")?.textContent).toContain("4,210");
    });
  });

  it("adds skill groups, adds gems, toggles Full DPS, selects main skill, and deletes groups", async () => {
    const client = await openLoadedBuild();
    await addGroupInSkillsTab("Aura", "Helmet");

    fireEvent.change(screen.getByLabelText("Gem name for Aura"), { target: { value: "Vitality" } });
    fireEvent.change(screen.getByLabelText("Gem level for Aura"), { target: { value: "21" } });
    fireEvent.change(screen.getByLabelText("Gem quality for Aura"), { target: { value: "20" } });
    expect(screen.getAllByRole("button", { name: "+ Add Gem" })).toHaveLength(1);
    fireEvent.submit(screen.getByLabelText("Gem name for Aura"));
    await screen.findByText("Vitality");

    fireEvent.click(screen.getByLabelText("Include Aura in Full DPS"));
    fireEvent.change(screen.getByLabelText("Main skill"), { target: { value: "2" } });
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.main_socket_group).toBe(2);
      expect(build.skills[1]?.include_in_full_dps).toBe(true);
    });

    fireEvent.click(screen.getByRole("button", { name: "Delete" }));
    // A group with gems asks before the delete.
    const dialog = await screen.findByRole("dialog", { name: "Delete Socket Group" });
    fireEvent.click(within(dialog).getByRole("button", { name: "Delete" }));
    await vi.waitFor(async () => {
      const build = await currentBuild(client);
      expect(build.skills).toHaveLength(1);
      expect(build.main_socket_group).toBe(1);
    });
  });

  it("shows debounced stat diff deltas when hovering a passive node", async () => {
    await openLoadedBuild();
    openTab("Tree");
    const canvas = await screen.findByLabelText("Passive tree");

    fireEvent.mouseMove(canvas, await nodePoint("keystone"));
    const tooltip = await screen.findByRole("tooltip");
    await vi.waitFor(() => {
      expect(tooltip.textContent).toContain("Allocating this node");
      expect(tooltip.textContent).toContain("+20 Total Life");
    });
    expect(tooltip.querySelector(".diff-pos")).toBeInstanceOf(HTMLElement);
  });

  it("refetches tree data when reloading game data for the same game", async () => {
    const base = createMockClient();
    const getTreeSpy = vi.spyOn(base, "getTreeViewportData");
    render(createElement(App, { client: base }));
    await screen.findByText("Game data: Not Loaded");

    await loadData("PoE 1");
    await vi.waitFor(() => {
      expect(getTreeSpy.mock.calls).toStrictEqual([["poe1"]]);
    });

    fireEvent.change(screen.getByLabelText("PoE 1 data directory"), {
      target: { value: "/other-data" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Load PoE 1 data" }));
    await vi.waitFor(() => {
      expect(getTreeSpy.mock.calls).toStrictEqual([["poe1"], ["poe1"]]);
    });
  });

  it("observes container resize with ResizeObserver and handles non-passive wheel zoom", async () => {
    const observe = vi.fn<() => void>();
    const disconnect = vi.fn<() => void>();
    class FakeResizeObserver {
      public observe = observe;
      public disconnect = disconnect;
    }
    vi.stubGlobal("ResizeObserver", FakeResizeObserver);

    await openLoadedBuild();
    openTab("Tree");
    const canvas = await screen.findByLabelText("Passive tree");
    expect(observe).toHaveBeenCalledWith(expect.any(HTMLElement));

    const wheelEvent = new WheelEvent("wheel", { bubbles: true, cancelable: true, deltaY: -100 });
    canvas.dispatchEvent(wheelEvent);
    expect(wheelEvent.defaultPrevented).toBe(true);
    vi.unstubAllGlobals();
  });

  it("sets, clears, and undoes the imbued support of a slotted PoE 1 group", async () => {
    const client = await openLoadedBuild();
    await addGroupInSkillsTab("Aura", "Helmet");

    const input = await screen.findByLabelText<HTMLInputElement>("Imbued support of Aura");
    const set = screen.getByRole<HTMLButtonElement>("button", {
      name: "Set imbued support of Aura",
    });
    const clear = screen.getByRole<HTMLButtonElement>("button", {
      name: "Clear imbued support of Aura",
    });
    expect([set.disabled, clear.disabled]).toStrictEqual([true, true]);

    fireEvent.change(input, { target: { value: "Arrogance" } });
    fireEvent.click(set);
    await vi.waitFor(async () => {
      await expect(imbuedSupportOfGroup(client, "Aura")).resolves.toBe("Arrogance");
    });
    expect(input.value).toBe("Arrogance");

    fireEvent.click(await screen.findByRole("button", { name: "Clear imbued support of Aura" }));
    await vi.waitFor(async () => {
      await expect(imbuedSupportOfGroup(client, "Aura")).resolves.toBeNull();
    });

    fireEvent.click(screen.getByRole("button", { name: "Undo" }));
    await vi.waitFor(async () => {
      await expect(imbuedSupportOfGroup(client, "Aura")).resolves.toBe("Arrogance");
    });
  });

  it("shows the imbued support control only for slotted groups of PoE 1", async () => {
    await openLoadedBuild();
    await addGroupInSkillsTab("Loose", "");
    expect(screen.queryByLabelText("Imbued support of Loose")).toBeNull();
    cleanup();

    await openLoadedBuild(POE2_XML);
    await addGroupInSkillsTab("Spark", "Helmet");
    expect(screen.queryByLabelText("Imbued support of Spark")).toBeNull();
  });

  it("rejects an imbued support on a group without a slot in the mock backend", async () => {
    const client = createMockClient();
    await client.importBuild(POE1_XML, "new");
    const build = await client.addSkillGroup("Loose", null);
    const index = build.skills.findIndex((group) => group.label === "Loose");
    await expect(client.setImbuedSupport(index, "Arrogance")).rejects.toThrow("slot");
  });
});
