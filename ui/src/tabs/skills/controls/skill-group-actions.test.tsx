// Group counts and indexes read clearer as literals.

// The IPC client is a mutable type that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { currentBuild, openTab, renderLoadedPoe1 } from "../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen } from "@testing-library/react";
import type { IpcClient } from "../../../backend/types";

async function openSkills(): Promise<IpcClient> {
  const client = await renderLoadedPoe1();
  openTab("Skills");
  await screen.findByText("Cleave", { selector: "span" });
  return client;
}

async function groupLabels(client: IpcClient): Promise<readonly (string | null)[]> {
  const build = await currentBuild(client);
  return build.skills.map((group) => group.label);
}

describe("skill group controls", () => {
  it("marks the main group and disables moves at the list ends", async () => {
    await openSkills();
    expect(screen.getByText("Main", { selector: ".skill-main-badge" })).toBeInstanceOf(HTMLElement);
    const up = screen.getByRole("button", { name: "Move skill group Main up" });
    const down = screen.getByRole("button", { name: "Move skill group Main down" });
    expect([up.hasAttribute("disabled"), down.hasAttribute("disabled")]).toStrictEqual([
      true,
      true,
    ]);
  });

  it("duplicates and moves a group", async () => {
    const client = await openSkills();
    fireEvent.click(screen.getByRole("button", { name: "Duplicate skill group Main" }));
    await vi.waitFor(async () => {
      await expect(groupLabels(client)).resolves.toStrictEqual(["Main", "Main"]);
    });
    fireEvent.change(screen.getByLabelText("New group label"), { target: { value: "B" } });
    fireEvent.click(screen.getByRole("button", { name: "+ Add Skill Group" }));
    fireEvent.click(await screen.findByRole("button", { name: "Move skill group B up" }));
    await vi.waitFor(async () => {
      await expect(groupLabels(client)).resolves.toStrictEqual(["Main", "B", "Main"]);
    });
  });

  it("asks before it deletes a group with gems, and Cancel keeps it", async () => {
    const client = await openSkills();
    fireEvent.click(screen.getByRole("button", { name: "Delete skill group Main" }));
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    await expect(groupLabels(client)).resolves.toStrictEqual(["Main"]);
    fireEvent.click(screen.getByRole("button", { name: "Delete skill group Main" }));
    fireEvent.click(screen.getByRole("button", { name: "Confirm delete skill group Main" }));
    await vi.waitFor(async () => {
      await expect(groupLabels(client)).resolves.toStrictEqual([]);
    });
  });

  it("pastes a copied group with Ctrl+V outside text fields and allows checkbox focus", async () => {
    const client = await openSkills();
    const text = "Label: Pasted\r\nCleave 20/0  1\r\n";
    fireEvent.paste(screen.getByLabelText("New group label"), {
      clipboardData: { getData: () => text },
    });
    const checkbox = screen.getByRole("checkbox", { name: "Enable gem Cleave" });
    fireEvent.paste(checkbox, { clipboardData: { getData: () => text } });
    await vi.waitFor(async () => {
      await expect(groupLabels(client)).resolves.toStrictEqual(["Main", "Pasted"]);
    });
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

  it("copies the group as upstream skill text", async () => {
    await openSkills();
    const writeText = vi.fn<(text: string) => Promise<void>>().mockResolvedValue();
    Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText } });
    fireEvent.click(screen.getByRole("button", { name: "Copy skill group Main" }));
    await screen.findByText("Copied!");
    expect(writeText).toHaveBeenCalledWith(
      expect.stringContaining("Label: Main\r\nSlot: Weapon 1"),
    );
  });
});
