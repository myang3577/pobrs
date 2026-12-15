// Tests for the Socket Groups list: buttons, drag-and-drop, keyboard/mouse shortcuts, and paste.

// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Indexes read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// The IPC client is a mutable type that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { currentBuild, openTab, renderLoadedPoe1 } from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import type { IpcClient } from "../../../backend/types";

async function openSkills(): Promise<IpcClient> {
  const client = await renderLoadedPoe1();
  openTab("Skills");
  await screen.findByRole("combobox", { name: "Gem name of Cleave" });
  return client;
}

async function groupLabels(client: IpcClient): Promise<readonly (string | null)[]> {
  const build = await currentBuild(client);
  return build.skills.map((group) => group.label);
}

function socketGroupRows(): HTMLElement[] {
  const list = screen.getByRole("listbox", { name: "Socket Groups:" });
  return within(list).getAllByRole("option");
}

function rowAt(index: number): HTMLElement {
  const row = socketGroupRows()[index];
  if (row === undefined) {
    throw new Error(`expected socket group row at index ${index}`);
  }
  return row;
}

async function addBlankGroup(expectedCount: number): Promise<void> {
  fireEvent.click(screen.getByRole("button", { name: "New" }));
  await vi.waitFor(() => {
    expect(socketGroupRows()).toHaveLength(expectedCount);
  });
}

function dragRow(from: HTMLElement, to: HTMLElement): void {
  const payload = new Map<string, string>();
  const dataTransfer = {
    getData: (type: string): string => payload.get(type) ?? "",
    setData: (type: string, value: string): void => {
      payload.set(type, value);
    },
    get types(): readonly string[] {
      return [...payload.keys()];
    },
  };
  fireEvent.dragStart(from, { dataTransfer });
  fireEvent.dragOver(to, { dataTransfer });
  fireEvent.drop(to, { dataTransfer });
}

describe("socket group list controls", () => {
  it("renders two-column master-detail with Usage Tips and upstream row suffixes", async () => {
    await openSkills();
    const first = rowAt(0);
    expect([first.textContent, first.getAttribute("aria-selected")]).toStrictEqual([
      "Main (Active) R",
      "true",
    ]);
    expect(screen.getByText("Usage Tips:")).toBeInstanceOf(HTMLElement);
    expect(
      screen.getByText("- You can copy/paste socket groups using Ctrl+C and Ctrl+V."),
    ).toBeInstanceOf(HTMLElement);
    expect(screen.queryByRole("button", { name: "Paste Group" })).toBeNull();
    expect(screen.queryByRole("button", { name: "+ Add Skill Group" })).toBeNull();
  });

  it("creates a blank group with New, selects it, focuses slot 1 gem name, and reorders by drag", async () => {
    const client = await openSkills();
    await addBlankGroup(2);
    const gemInput = screen.getByLabelText("Gem name for <No active skills>");
    expect(document.activeElement).toBe(gemInput);

    const labelInput = screen.getByLabelText("Label of <No active skills>");
    fireEvent.change(labelInput, { target: { value: "Auras" } });
    fireEvent.blur(labelInput);
    await screen.findByLabelText("Enable skill group Auras");

    dragRow(rowAt(1), rowAt(0));
    await vi.waitFor(async () => {
      await expect(groupLabels(client)).resolves.toStrictEqual(["Auras", "Main"]);
    });
  });

  it("deletes an empty group immediately, and asks before deleting a group with gems", async () => {
    const client = await openSkills();
    await addBlankGroup(2);
    fireEvent.click(screen.getByRole("button", { name: "Delete" }));
    await vi.waitFor(async () => {
      await expect(groupLabels(client)).resolves.toStrictEqual(["Main"]);
    });
    expect(screen.queryByRole("dialog")).toBeNull();

    const mainRow = rowAt(0);
    fireEvent.click(mainRow);
    fireEvent.click(screen.getByRole("button", { name: "Delete" }));
    const cancelDialog = await screen.findByRole("dialog", { name: "Delete Socket Group" });
    expect(cancelDialog.textContent).toContain("Are you sure you want to delete 'Main'?");
    fireEvent.click(within(cancelDialog).getByRole("button", { name: "Cancel" }));
    await expect(groupLabels(client)).resolves.toStrictEqual(["Main"]);

    fireEvent.keyDown(mainRow, { key: "Delete" });
    const confirmDialog = await screen.findByRole("dialog", { name: "Delete Socket Group" });
    fireEvent.click(within(confirmDialog).getByRole("button", { name: "Delete" }));
    await vi.waitFor(async () => {
      await expect(groupLabels(client)).resolves.toStrictEqual([]);
    });
  });

  it("confirms Delete All with upstream wording", async () => {
    const client = await openSkills();
    fireEvent.click(screen.getByRole("button", { name: "Delete All" }));
    const dialog = await screen.findByRole("dialog", { name: "Delete All" });
    expect(dialog.textContent).toContain(
      "Are you sure you want to delete all socket groups in this build?",
    );
    fireEvent.click(within(dialog).getByRole("button", { name: "Delete" }));
    await vi.waitFor(async () => {
      await expect(groupLabels(client)).resolves.toStrictEqual([]);
    });
  });

  it("copies with Ctrl+C and pastes with Ctrl+V outside text fields", async () => {
    const client = await openSkills();
    const writeText = vi.fn<(text: string) => Promise<void>>().mockResolvedValue();
    Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText } });

    fireEvent.keyDown(rowAt(0), { ctrlKey: true, key: "c" });
    await vi.waitFor(() => {
      expect(writeText).toHaveBeenCalledWith(
        expect.stringContaining("Label: Main\r\nSlot: Weapon 1"),
      );
    });

    const text = "Label: Pasted\r\nCleave 20/0  1\r\n";
    fireEvent.paste(screen.getByLabelText("Label of Main"), {
      clipboardData: { getData: () => text },
    });
    const checkbox = screen.getByRole("checkbox", { name: "Enable gem Cleave" });
    fireEvent.paste(checkbox, { clipboardData: { getData: () => text } });
    await vi.waitFor(async () => {
      await expect(groupLabels(client)).resolves.toStrictEqual(["Main", "Pasted"]);
    });
    await screen.findByLabelText("Enable skill group Pasted");
  });

  it("ignores Ctrl+V skill group paste while a modal dialog is open", async () => {
    const client = await openSkills();
    const dialog = document.createElement("div");
    dialog.setAttribute("role", "dialog");
    document.body.append(dialog);
    try {
      fireEvent.paste(document.body, {
        clipboardData: { getData: () => "Label: Blocked\r\nCleave 20/0  1\r\n" },
      });
      await expect(groupLabels(client)).resolves.toStrictEqual(["Main"]);
    } finally {
      dialog.remove();
    }
  });

  it("supports Ctrl+Click, Ctrl+Right click, and Right click on list rows", async () => {
    const client = await openSkills();
    const mainRow = rowAt(0);
    fireEvent.click(mainRow, { ctrlKey: true });
    await vi.waitFor(() => {
      expect(mainRow.textContent).toContain("(Disabled) (Forced Active)");
    });
    fireEvent.contextMenu(mainRow, { button: 2, ctrlKey: true });
    await vi.waitFor(() => {
      expect(mainRow.textContent).toContain("(FullDPS)");
    });

    await addBlankGroup(2);
    fireEvent.contextMenu(rowAt(1), { button: 2 });
    await vi.waitFor(async () => {
      expect(rowAt(1).textContent).toContain("(Active)");
      const build = await currentBuild(client);
      expect(build.main_socket_group).toBe(2);
    });
    expect(rowAt(0).textContent).not.toContain("(Forced Active)");
    expect(rowAt(0).textContent).not.toContain("(Active)");
  });

  it("disables Delete and shows a message modal when pressing Delete on an item-granted group", async () => {
    await renderLoadedPoe1();
    openTab("Items");
    fireEvent.change(screen.getByLabelText("Item slot"), { target: { value: "Helmet" } });
    fireEvent.change(screen.getByLabelText("Custom item text"), {
      target: { value: "Rarity: RARE\nCold Crown\nIron Crown\nGrants Level 20 Envy" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Equip" }));
    await vi.waitFor(() => {
      const helmet = screen.getByRole<HTMLSelectElement>("combobox", { name: "Item in Helmet" });
      expect(helmet.selectedOptions[0]?.textContent).toBe("Cold Crown — Iron Crown");
    });
    openTab("Skills");
    await vi.waitFor(() => {
      expect(socketGroupRows()).toHaveLength(2);
    });
    const envyRow = rowAt(1);
    fireEvent.click(envyRow);
    expect(screen.getByRole<HTMLButtonElement>("button", { name: "Delete" }).disabled).toBe(true);
    fireEvent.keyDown(envyRow, { key: "Backspace" });
    const dialog = await screen.findByRole("dialog", { name: "Delete Socket Group" });
    expect(dialog.textContent).toContain(
      "This socket group cannot be deleted as it is created by an equipped item.",
    );
    fireEvent.click(within(dialog).getByRole("button", { name: "OK" }));
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});
