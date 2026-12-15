// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import { POE2_XML, importBuild, openTab, renderApp } from "../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";

describe("build planner note editors", () => {
  it("edits the note of a gem on Shift + right-click", async () => {
    const client = await renderApp();
    await importBuild(POE2_XML);
    const setNote = vi.spyOn(client, "setBuildPlannerNote");
    openTab("Skills");
    const gem = await screen.findByRole("combobox", { name: "Gem name of Cleave" });
    fireEvent.contextMenu(gem);
    expect(screen.queryByRole("dialog")).toBeNull();
    fireEvent.contextMenu(gem, { shiftKey: true });
    const dialog = await screen.findByRole("dialog", { name: "Note: Cleave" });
    const note = within(dialog).getByLabelText<HTMLTextAreaElement>("Note");
    fireEvent.change(note, { target: { value: "Use it" } });
    note.setSelectionRange(0, 3);
    fireEvent.click(within(dialog).getByRole("button", { name: "Bold" }));
    expect(note.value).toBe("<b>{Use} it");
    fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));
    await vi.waitFor(() => {
      expect(setNote).toHaveBeenCalledWith(
        { gem_index: 0, group_index: 0, kind: "gem" },
        "<b>{Use} it",
      );
    });
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("edits the note of an item slot and inserts the generated item text", async () => {
    const client = await renderApp();
    await importBuild(POE2_XML);
    const setNote = vi.spyOn(client, "setBuildPlannerNote");
    openTab("Items");
    const button = await screen.findByRole("button", { name: /^Build planner note of /u });
    const slot = String(button.getAttribute("aria-label")).replace("Build planner note of ", "");
    fireEvent.click(button);
    const dialog = await screen.findByRole("dialog", { name: slot });
    fireEvent.click(within(dialog).getByRole("button", { name: "Add Item Text" }));
    expect(within(dialog).getByLabelText<HTMLTextAreaElement>("Note").value).toBe(
      `Generated text of ${slot}`,
    );
    fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));
    await vi.waitFor(() => {
      expect(setNote).toHaveBeenCalledWith({ kind: "slot", slot }, `Generated text of ${slot}`);
    });

    // The editor shows the saved note the next time it opens.
    fireEvent.click(button);
    const again = await screen.findByRole("dialog", { name: slot });
    expect(within(again).getByLabelText<HTMLTextAreaElement>("Note").value).toBe(
      `Generated text of ${slot}`,
    );
  });
});
