// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Test mocks require async signatures without await.

import {
  POE1_XML,
  createDeferred,
  currentBuild,
  importBuild,
  loadData,
  openTab,
  renderLoadedPoe1,
} from "./test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { App } from "../App";
import type { BuildView } from "../backend/types";
import { createElement } from "react";
import { createMockClient } from "../backend/mock-backend";

describe("edit errors", () => {
  it("shows the error of an edit that fails and still applies the edit after it", async () => {
    const client = createMockClient();
    render(createElement(App, { client }));
    await screen.findByText("Game data: Not Loaded");
    await loadData("PoE 1");
    await importBuild(POE1_XML);
    const base = await currentBuild(client);

    const toggle = vi.spyOn(client, "toggleSkillGroup");
    toggle
      .mockRejectedValueOnce(new Error("earlier edit failed"))
      .mockResolvedValueOnce({ ...base, notes: "newer-edit" });

    openTab("Skills");
    const checkbox = screen.getByLabelText("Enable skill group Main");
    fireEvent.click(checkbox);
    fireEvent.click(checkbox);

    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("earlier edit failed");
    // The newer edit still replaced the build.
    await vi.waitFor(() => {
      openTab("Notes");
      expect(screen.getByLabelText<HTMLTextAreaElement>("Build notes").value).toBe("newer-edit");
    });
  });
});

describe("edit ordering", () => {
  it("runs edits in order and skips redundant tree fetches on inactive load", async () => {
    const client = createMockClient();
    const getTreeSpy = vi.spyOn(client, "getTreeViewportData");
    render(createElement(App, { client }));
    await screen.findByText("Game data: Not Loaded");

    await loadData("PoE 1");
    await importBuild(POE1_XML);
    const callCountBeforeInactiveLoad = getTreeSpy.mock.calls.length;

    // Loading inactive PoE 2 data while PoE 1 is active must not refetch PoE 1 tree.
    await loadData("PoE 2");
    expect(getTreeSpy).toHaveBeenCalledTimes(callCountBeforeInactiveLoad);

    // Edits run in call order: the slower first edit finishes before the second one starts.
    const base = await currentBuild(client);
    const firstEdit = createDeferred<BuildView>();
    const toggleSpy = vi.spyOn(client, "toggleSkillGroup");
    toggleSpy
      .mockImplementationOnce(async () => firstEdit.promise)
      .mockResolvedValueOnce({ ...base, notes: "newer-edit" });

    openTab("Skills");
    const checkbox = screen.getByLabelText("Enable skill group Main");
    fireEvent.click(checkbox);
    fireEvent.click(checkbox);
    await vi.waitFor(() => {
      expect(toggleSpy).toHaveBeenCalledExactlyOnceWith(0);
    });
    expect(toggleSpy).toHaveBeenCalledExactlyOnceWith(0);
    firstEdit.resolve({ ...base, notes: "first-edit" });
    await vi.waitFor(() => {
      expect(toggleSpy).toHaveBeenCalledTimes(2);
    });
    // The newer edit result is the last one, so it stays.
    await vi.waitFor(() => {
      openTab("Notes");
      expect(screen.getByLabelText<HTMLTextAreaElement>("Build notes").value).toBe("newer-edit");
    });
  });
});

describe("failed form submits", () => {
  it("preserves form inputs when openItemText, addGem, or addSkillGroup fails", async () => {
    const client = await renderLoadedPoe1();
    vi.spyOn(client, "openItemText").mockRejectedValueOnce(new Error("open failed"));
    vi.spyOn(client, "addSkillGroup").mockRejectedValueOnce(new Error("group failed"));
    vi.spyOn(client, "addGem").mockRejectedValueOnce(new Error("gem failed"));

    openTab("Items");
    fireEvent.click(screen.getByRole("button", { name: "Create custom..." }));
    const itemBox = screen.getByLabelText<HTMLTextAreaElement>("Item text");
    fireEvent.change(itemBox, {
      target: {
        value: "Item Class: Belts\nRarity: RARE\nTest Belt\nLeather Belt\n--------\n+10 Life",
      },
    });
    fireEvent.click(screen.getByRole("button", { name: "Create" }));
    await screen.findByRole("alert");
    expect(itemBox.value).toContain("Test Belt");
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));

    openTab("Skills");
    const groupInput = screen.getByLabelText<HTMLInputElement>("New group label");
    fireEvent.change(groupInput, { target: { value: "Aura Setup" } });
    fireEvent.click(screen.getByRole("button", { name: "+ Add Skill Group" }));
    await screen.findByRole("alert");
    expect(groupInput.value).toBe("Aura Setup");

    const gemInput = screen.getByLabelText<HTMLInputElement>("Gem name for Main");
    fireEvent.change(gemInput, { target: { value: "Determination" } });
    fireEvent.submit(gemInput);
    await screen.findByRole("alert");
    expect(gemInput.value).toBe("Determination");
  });
});
