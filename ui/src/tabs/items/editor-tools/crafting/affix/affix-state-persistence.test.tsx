// Test bodies read as one sequence of user crafting steps.
/* oxlint-disable eslint/max-statements */

import {
  POE1_XML,
  importBuild,
  loadData,
  openTab,
  renderApp,
} from "../../../../../testing/test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen } from "@testing-library/react";
import { openSlotItem } from "../../../../../testing/fixtures/items-ui";

describe("affix picker state persistence across item edits", () => {
  it("preserves search, filters, and Fractured toggle while refreshing slot counts", async () => {
    await renderApp();
    await loadData("PoE 1");
    await importBuild(POE1_XML);
    openTab("Items");

    await openSlotItem("Ring 1");
    fireEvent.click(screen.getByRole("button", { name: "Add Affix" }));
    await screen.findByRole("list", { name: "Available affixes" });

    const typeSelect = screen.getByLabelText<HTMLSelectElement>("Affix type");
    const sourceSelect = screen.getByLabelText<HTMLSelectElement>("Affix source");
    const searchInput = screen.getByLabelText<HTMLInputElement>("Search affixes");
    const fracturedToggle = screen.getByRole<HTMLInputElement>("checkbox", { name: "Fractured" });

    fireEvent.change(typeSelect, { target: { value: "prefix" } });
    fireEvent.change(sourceSelect, { target: { value: "explicit" } });
    fireEvent.change(searchInput, { target: { value: "life" } });
    fireEvent.click(fracturedToggle);

    const addLife = await screen.findByRole<HTMLButtonElement>("button", {
      name: "Add +(100-109) to maximum Life",
    });
    fireEvent.click(addLife);

    await vi.waitFor(() => {
      expect(screen.getByLabelText("Affix slot counts").textContent).toContain("Prefixes 1 / 3");
    });
    expect(searchInput.value).toBe("life");
    expect(typeSelect.value).toBe("prefix");
    expect(sourceSelect.value).toBe("explicit");
    expect(fracturedToggle.checked).toBe(true);
    expect(
      screen.getByRole<HTMLButtonElement>("button", { name: "Add +(100-109) to maximum Life" })
        .disabled,
    ).toBe(true);
  });
});
