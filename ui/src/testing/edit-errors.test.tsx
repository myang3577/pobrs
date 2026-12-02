// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Test mocks require async signatures without await.

import { POE1_XML, currentBuild, importBuild, loadData, openTab } from "./test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { App } from "../App";
import { createElement } from "react";
import { createMockClient } from "../backend/mock-backend";

describe("edit errors", () => {
  it("shows the error of an earlier edit that fails after a newer edit started", async () => {
    const client = createMockClient();
    render(createElement(App, { client }));
    await screen.findByText("Game data: Not Loaded");
    await loadData("PoE 1");
    await importBuild(POE1_XML);
    const base = await currentBuild(client);

    const toggle = vi.spyOn(client, "toggleSkillGroup");
    toggle
      .mockImplementationOnce(async () => {
        // Fail only after the newer edit started.
        await vi.waitFor(() => {
          expect(toggle).toHaveBeenCalledTimes(2);
        });
        throw new Error("earlier edit failed");
      })
      .mockResolvedValueOnce({ ...base, notes: "newer-edit" });

    openTab("Skills");
    const checkbox = screen.getByLabelText("Enable skill group Main");
    fireEvent.click(checkbox);
    fireEvent.click(checkbox);

    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("earlier edit failed");
    // The newer edit still replaced the build.
    openTab("Notes");
    expect(screen.getByLabelText<HTMLTextAreaElement>("Build notes").value).toBe("newer-edit");
  });
});
