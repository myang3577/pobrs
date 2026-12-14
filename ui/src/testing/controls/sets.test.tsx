// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { POE1_XML, currentBuild, importBuild, loadData, openTab, renderApp } from "../test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen } from "@testing-library/react";
import type { IpcClient } from "../../backend/types";

async function openWithBuild(tab: string): Promise<IpcClient> {
  const client = await renderApp();
  await loadData("PoE 1");
  await importBuild(POE1_XML);
  openTab(tab);
  return client;
}

function select(label: string): HTMLSelectElement {
  return screen.getByLabelText<HTMLSelectElement>(label);
}

/** The titles of the sets. The entry that opens the tree spec manager is not a set. */
function optionTexts(label: string): string[] {
  return [...select(label).options]
    .filter((option) => option.value !== "manage")
    .map((option) => option.text);
}

async function deleteActiveAndExpect(label: string, expectedCount: number): Promise<void> {
  fireEvent.click(screen.getByRole("button", { name: `Delete ${label}` }));
  if (label === "Tree Spec") {
    fireEvent.click(screen.getByRole("button", { name: "Confirm delete Tree Spec" }));
  }
  await vi.waitFor(() => {
    expect(optionTexts(label)).toHaveLength(expectedCount);
  });
}

async function createThirdSet(tab: string, label: string): Promise<IpcClient> {
  const client = await openWithBuild(tab);
  fireEvent.click(screen.getByRole("button", { name: `New ${label}` }));
  await vi.waitFor(() => {
    expect(optionTexts(label)).toHaveLength(3);
  });
  expect(select(label).value).toBe("3");
  return client;
}

function moveButton(direction: "down" | "up"): HTMLButtonElement {
  return screen.getByRole("button", { name: `Move Tree Spec ${direction}` });
}

describe("set selectors", () => {
  it.each([
    ["Tree", "Tree Spec", "active_spec"],
    ["Items", "Item Set", "active_item_set"],
    ["Skills", "Skill Set", "active_skill_set"],
    ["Configuration", "Config Set", "active_config_set"],
  ] as const)("switches the %s set and undoes it", async (tab, label, field) => {
    const client = await openWithBuild(tab);
    expect(optionTexts(label)).toStrictEqual([
      "Default",
      expect.stringMatching(/^(?:Tree|Set) 2$/u),
    ]);
    expect(select(label).value).toBe("1");

    fireEvent.change(select(label), { target: { value: "2" } });
    await vi.waitFor(() => {
      expect(select(label).value).toBe("2");
    });
    await expect(currentBuild(client)).resolves.toMatchObject({ can_undo: true, [field]: 2 });

    await client.undoBuild();
    await expect(currentBuild(client)).resolves.toMatchObject({ [field]: 1 });
  });

  it.each([
    ["Tree", "Tree Spec"],
    ["Items", "Item Set"],
    ["Skills", "Skill Set"],
    ["Configuration", "Config Set"],
  ] as const)(
    "creates, copies, renames, deletes, guards last set, and undoes on %s",
    async (tab, label) => {
      await createThirdSet(tab, label);

      fireEvent.click(screen.getByRole("button", { name: `Copy ${label}` }));
      await vi.waitFor(() => {
        expect(optionTexts(label)).toHaveLength(4);
      });
      expect(optionTexts(label)[3]).toMatch(/\(Copy\)$/u);

      fireEvent.click(screen.getByRole("button", { name: `Rename ${label}` }));
      const titleInput = screen.getByLabelText<HTMLInputElement>(`New title for ${label}`);
      fireEvent.change(titleInput, { target: { value: "Endgame" } });
      fireEvent.click(screen.getByRole("button", { name: "Save" }));
      await vi.waitFor(() => {
        expect(optionTexts(label)[3]).toBe("Endgame");
      });

      const deleteButton = screen.getByRole<HTMLButtonElement>("button", {
        name: `Delete ${label}`,
      });
      expect(deleteButton.disabled).toBe(false);

      // Delete down to a single set, then verify the last-set guard disables Delete.
      await deleteActiveAndExpect(label, 3);
      await deleteActiveAndExpect(label, 2);
      await deleteActiveAndExpect(label, 1);
      expect(
        screen.getByRole<HTMLButtonElement>("button", { name: `Delete ${label}` }).disabled,
      ).toBe(true);

      // Undo restores the deleted set and re-enables Delete.
      fireEvent.click(screen.getByRole("button", { name: "Undo" }));
      await vi.waitFor(() => {
        expect(optionTexts(label)).toHaveLength(2);
      });
      expect(
        screen.getByRole<HTMLButtonElement>("button", { name: `Delete ${label}` }).disabled,
      ).toBe(false);
    },
  );

  it("cancels the delete of a tree spec", async () => {
    await openWithBuild("Tree");
    fireEvent.click(screen.getByRole("button", { name: "Delete Tree Spec" }));
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(screen.queryByRole("button", { name: "Confirm delete Tree Spec" })).toBeNull();
    expect(optionTexts("Tree Spec")).toHaveLength(2);
  });

  it("moves the active tree spec and keeps its nodes", async () => {
    const client = await createThirdSet("Tree", "Tree Spec");
    expect(moveButton("down").disabled).toBe(true);
    const before = await currentBuild(client);

    fireEvent.click(screen.getByRole("button", { name: "Move Tree Spec up" }));
    await vi.waitFor(() => {
      expect(optionTexts("Tree Spec")).toStrictEqual(["Default", "Tree 3", "Tree 2"]);
    });
    expect(moveButton("down").disabled).toBe(false);
    const after = await currentBuild(client);
    expect(after.allocated_nodes).toStrictEqual(before.allocated_nodes);

    fireEvent.change(select("Tree Spec"), { target: { value: "1" } });
    await vi.waitFor(async () => {
      const first = await currentBuild(client);
      expect(first.allocated_nodes).toStrictEqual([1, 2, 3, 4]);
    });
  });

  it("switches the weapon set of the active item set", async () => {
    const client = await openWithBuild("Items");
    const set1 = screen.getByRole("button", { name: "Weapon Set I" });
    const set2 = screen.getByRole("button", { name: "Weapon Set II" });
    expect(set1.getAttribute("aria-pressed")).toBe("true");
    expect(set2.getAttribute("aria-pressed")).toBe("false");
    expect(screen.queryByText("Weapon 1 / Weapon 2")).not.toBeNull();

    fireEvent.click(set2);
    await vi.waitFor(() => {
      expect(
        screen.getByRole("button", { name: "Weapon Set II" }).getAttribute("aria-pressed"),
      ).toBe("true");
    });
    expect(screen.queryByText("Weapon 1 Swap / Weapon 2 Swap")).not.toBeNull();
    await expect(currentBuild(client)).resolves.toMatchObject({ weapon_set: 2 });

    fireEvent.click(screen.getByRole("button", { name: "Weapon Set I" }));
    await vi.waitFor(() => {
      expect(
        screen.getByRole("button", { name: "Weapon Set I" }).getAttribute("aria-pressed"),
      ).toBe("true");
    });
  });

  it.each([
    ["Tree", "Tree Spec", "active_spec"],
    ["Items", "Item Set", "active_item_set"],
    ["Skills", "Skill Set", "active_skill_set"],
    ["Configuration", "Config Set", "active_config_set"],
  ] as const)(
    "activates the previous middle set when deleting the active third %s set",
    async (tab, label, field) => {
      const client = await createThirdSet(tab, label);

      await deleteActiveAndExpect(label, 2);
      expect(select(label).value).toBe("2");
      await expect(currentBuild(client)).resolves.toMatchObject({ [field]: 2 });
    },
  );

  it("rejects an unknown set in the mock backend", async () => {
    const client = await openWithBuild("Items");
    await expect(client.setActiveItemSet(9)).rejects.toThrow("item set 9 not found");
    await expect(client.setActiveSpec(0)).rejects.toThrow("tree spec 0 not found");
  });
});
