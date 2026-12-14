// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers */

// Props and DOM nodes are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { importBuild, renderApp } from "../../../testing/test-support";
import type { IpcClient } from "../../../backend/types";

const SINGLE_SET_XML = `<PathOfBuilding>
  <Build level="30" className="Marauder"/>
  <Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree>
</PathOfBuilding>`;

async function renderSingleLoadoutApp(): Promise<IpcClient> {
  const client = await renderApp();
  await importBuild(SINGLE_SET_XML);
  return client;
}

function loadoutSelect(): HTMLSelectElement {
  return screen.getByRole("combobox", { name: "Loadouts" });
}

function optionTexts(select: HTMLSelectElement): readonly string[] {
  return [...select.options].map((option) => option.textContent ?? "");
}

function requireAt<TItem>(items: readonly TItem[], index: number): TItem {
  const item = items[index];
  if (item === undefined) {
    throw new Error(`expected item at index ${index}`);
  }
  return item;
}

function openManage(): HTMLElement {
  fireEvent.change(loadoutSelect(), { target: { value: "__manage__" } });
  return screen.getByRole("dialog", { name: "Manage Loadouts" });
}

async function createLoadout(manage: HTMLElement, name: string): Promise<HTMLElement> {
  fireEvent.click(within(manage).getByRole("button", { name: "New" }));
  const dialog = screen.getByRole("dialog", { name: "New Loadout" });
  fireEvent.change(within(dialog).getByRole("textbox"), { target: { value: name } });
  fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));
  return screen.findByRole("dialog", { name: "Manage Loadouts" });
}

describe("loadouts dropdown and manage loadouts modal", () => {
  it("always enables the top-bar dropdown with upstream options, Sync, and Help", async () => {
    await renderSingleLoadoutApp();
    const select = loadoutSelect();
    expect({
      disabled: select.disabled,
      options: optionTexts(select),
      selected: select.selectedOptions[0]?.textContent,
    }).toStrictEqual({
      disabled: false,
      options: ["Loadouts:", "Default", "-----", "Manage", "Sync", "Help >>"],
      selected: "Default",
    });

    fireEvent.change(select, { target: { value: "__sync__" } });
    expect(select.selectedOptions[0]?.textContent).toBe("Default");

    fireEvent.change(select, { target: { value: "__help__" } });
    const help = screen.getByRole("dialog", { name: "Loadouts" });
    expect(help.textContent).toContain("Loadouts can be selected from the dropdown");
    fireEvent.click(within(help).getByRole("button", { name: "Close" }));
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("validates duplicate names and supports New, Copy, and F2 Rename", async () => {
    await renderSingleLoadoutApp();
    let manage = openManage();

    expect([
      within(manage).getByRole<HTMLButtonElement>("button", { name: "Rename" }).disabled,
      within(manage).getByRole<HTMLButtonElement>("button", { name: "Copy" }).disabled,
      within(manage).getByRole<HTMLButtonElement>("button", { name: "Delete" }).disabled,
    ]).toStrictEqual([true, true, true]);
    expect(within(manage).getByRole("listitem").textContent).toMatch(
      /Default \(.*points\)\s+\(Current\)/u,
    );

    // Duplicate name disables Save.
    fireEvent.click(within(manage).getByRole("button", { name: "New" }));
    const newDialog = screen.getByRole("dialog", { name: "New Loadout" });
    const nameInput = within(newDialog).getByRole<HTMLInputElement>("textbox", {
      name: "Enter name for this loadout",
    });
    fireEvent.change(nameInput, { target: { value: "Default" } });
    expect(
      within(newDialog).getByRole<HTMLButtonElement>("button", { name: "Save" }).disabled,
    ).toBe(true);
    fireEvent.change(nameInput, { target: { value: "Bossing" } });
    fireEvent.click(within(newDialog).getByRole("button", { name: "Save" }));
    manage = await screen.findByRole("dialog", { name: "Manage Loadouts" });

    // Copy Default into Mapping, then F2-rename Mapping to Clear.
    fireEvent.click(within(manage).getByRole("button", { name: /^Default /u }));
    fireEvent.click(within(manage).getByRole("button", { name: "Copy" }));
    const copyDialog = screen.getByRole("dialog", { name: "Copy Loadout" });
    fireEvent.change(within(copyDialog).getByRole("textbox"), { target: { value: "Mapping" } });
    fireEvent.click(within(copyDialog).getByRole("button", { name: "Save" }));
    manage = await screen.findByRole("dialog", { name: "Manage Loadouts" });

    fireEvent.keyDown(within(manage).getByRole("button", { name: /^Mapping /u }), { key: "F2" });
    const renameDialog = screen.getByRole("dialog", { name: "Rename Loadout" });
    fireEvent.change(within(renameDialog).getByRole("textbox"), { target: { value: "Clear" } });
    fireEvent.click(within(renameDialog).getByRole("button", { name: "Save" }));
    manage = await screen.findByRole("dialog", { name: "Manage Loadouts" });
    expect(
      within(manage)
        .getAllByRole("listitem")
        .map((row) => row.textContent),
    ).toStrictEqual([
      expect.stringMatching(/^Default /u),
      expect.stringMatching(/^Bossing /u),
      expect.stringMatching(/^Clear /u),
    ]);
  });

  it("keeps the rename dialog with the error when the rename fails", async () => {
    const client = await renderSingleLoadoutApp();
    let manage = await createLoadout(openManage(), "Bossing");
    vi.spyOn(client, "editLoadout").mockRejectedValueOnce(
      new Error("loadout 'Mapping' already exists"),
    );

    fireEvent.keyDown(within(manage).getByRole("button", { name: /^Bossing /u }), { key: "F2" });
    const renameDialog = screen.getByRole("dialog", { name: "Rename Loadout" });
    fireEvent.change(within(renameDialog).getByRole("textbox"), { target: { value: "Mapping" } });
    fireEvent.click(within(renameDialog).getByRole("button", { name: "Save" }));
    const alert = await within(renameDialog).findByRole("alert");
    expect(alert.textContent).toContain("loadout 'Mapping' already exists");

    fireEvent.click(within(renameDialog).getByRole("button", { name: "Cancel" }));
    manage = screen.getByRole("dialog", { name: "Manage Loadouts" });
    expect(
      within(manage)
        .getByRole("button", { name: /^Bossing /u })
        .getAttribute("aria-pressed"),
    ).toBe("true");
  });

  it("double-clicks to switch, drag-reorders, deletes with confirm, and switches via dropdown", async () => {
    const client = await renderSingleLoadoutApp();
    let manage = openManage();
    manage = await createLoadout(manage, "Bossing");
    manage = await createLoadout(manage, "Clear");

    fireEvent.doubleClick(within(manage).getByRole("button", { name: /^Default /u }));
    await waitFor(() => {
      expect(loadoutSelect().selectedOptions[0]?.textContent).toBe("Default");
    });

    const firstBtn = within(manage).getByRole("button", { name: /^Default /u });
    const thirdBtn = within(manage).getByRole("button", { name: /^Clear /u });
    fireEvent.dragStart(thirdBtn, { dataTransfer: { effectAllowed: "move" } });
    fireEvent.dragOver(firstBtn);
    fireEvent.drop(firstBtn);
    await waitFor(() => {
      expect(within(manage).getAllByRole("listitem")[0]?.textContent).toMatch(/^Clear /u);
    });

    fireEvent.click(within(manage).getByRole("button", { name: /^Clear /u }));
    fireEvent.click(within(manage).getByRole("button", { name: "Delete" }));
    const confirm = screen.getByRole("dialog", { name: "Delete Loadout" });
    expect(confirm.textContent).toContain("Are you sure you want to delete 'Clear'?");
    fireEvent.click(within(confirm).getByRole("button", { name: "Delete" }));

    manage = await screen.findByRole("dialog", { name: "Manage Loadouts" });
    fireEvent.click(within(manage).getByRole("button", { name: "Done" }));

    fireEvent.change(loadoutSelect(), { target: { value: "1" } });
    await waitFor(() => {
      expect(loadoutSelect().selectedOptions[0]?.textContent).toBe("Bossing");
    });
    const build = await client.getBuildView();
    const activeSpec = build?.tree_specs.find((spec) => spec.id === build.active_spec);
    expect(activeSpec?.title).toBe("Bossing");
  });

  it("creates a custom loadout with upstream picker order", async () => {
    await renderSingleLoadoutApp();
    let manage = openManage();
    fireEvent.click(within(manage).getByRole("button", { name: "New/Copy Custom" }));
    const dialog = screen.getByRole("dialog", { name: "Create Custom Loadout" });
    const comboboxes = within(dialog).getAllByRole<HTMLSelectElement>("combobox");
    expect(comboboxes.map((box) => box.getAttribute("aria-label"))).toStrictEqual([
      "Copy from Tree:",
      "Copy from Skill Set:",
      "Copy from Item Set:",
      "Copy from Config Set:",
    ]);
    const treeBox = requireAt(comboboxes, 0);
    const itemBox = requireAt(comboboxes, 2);
    fireEvent.change(within(dialog).getByRole("textbox"), { target: { value: "Hybrid" } });
    fireEvent.change(treeBox, { target: { value: "1" } });
    fireEvent.change(itemBox, { target: { value: "1" } });
    fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));

    manage = await screen.findByRole("dialog", { name: "Manage Loadouts" });
    expect(within(manage).getByRole("button", { name: /^Hybrid /u })).toBeDefined();
  });
});
