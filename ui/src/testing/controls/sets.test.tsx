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

describe("set selectors", () => {
  it.each([
    ["Tree", "Tree Spec", "active_spec"],
    ["Items", "Item Set", "active_item_set"],
    ["Skills", "Skill Set", "active_skill_set"],
    ["Config", "Config Set", "active_config_set"],
  ] as const)("switches the %s set and undoes it", async (tab, label, field) => {
    const client = await openWithBuild(tab);
    expect([...select(label).options].map((option) => option.text)).toStrictEqual([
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

  it("toggles the weapon set of the active item set", async () => {
    const client = await openWithBuild("Items");
    const toggle = screen.getByRole("button", { name: "Weapon Set I" });
    expect(toggle.getAttribute("aria-pressed")).toBe("false");
    expect(screen.queryByText("Weapon 1 / Weapon 2")).not.toBeNull();

    fireEvent.click(toggle);
    const swapped = await screen.findByRole("button", { name: "Weapon Set II" });
    expect(swapped.getAttribute("aria-pressed")).toBe("true");
    expect(screen.queryByText("Weapon 1 Swap / Weapon 2 Swap")).not.toBeNull();
    await expect(currentBuild(client)).resolves.toMatchObject({ use_second_weapon_set: true });

    fireEvent.click(swapped);
    await screen.findByRole("button", { name: "Weapon Set I" });
  });

  it("rejects an unknown set in the mock backend", async () => {
    const client = await openWithBuild("Items");
    await expect(client.setActiveItemSet(9)).rejects.toThrow("item set 9 not found");
    await expect(client.setActiveSpec(0)).rejects.toThrow("tree spec 0 not found");
  });
});
