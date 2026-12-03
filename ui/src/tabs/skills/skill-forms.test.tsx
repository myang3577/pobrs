// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Indexes, zero, one, and geometry or format values read clearer as literals.

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

// Test mocks require async signatures without await.
/* oxlint-disable typescript/require-await */

import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { openTab, renderLoadedPoe1 } from "../../testing/test-support";
import { AddSkillGroupForm } from "./AddSkillGroupForm";
import { createElement } from "react";

describe("add gem form", () => {
  it("clamps and defaults the integer fields", async () => {
    const client = await renderLoadedPoe1();
    openTab("Skills");
    const addGemSpy = vi.spyOn(client, "addGem");
    fireEvent.change(screen.getByLabelText("Gem name for Main"), { target: { value: "Grace" } });
    fireEvent.change(screen.getByLabelText("Gem level for Main"), { target: { value: "" } });
    fireEvent.change(screen.getByLabelText("Gem quality for Main"), {
      target: { value: "-3.4" },
    });
    fireEvent.submit(screen.getByLabelText("Gem name for Main"));
    await vi.waitFor(() => {
      expect(addGemSpy).toHaveBeenCalledWith({
        groupIndex: 0,
        level: 20,
        nameSpec: "Grace",
        quality: 0,
      });
    });
  });
});

describe("add skill group form", () => {
  it("updates PoE 2 slots and resets incompatible slot selection when switching games", async () => {
    const onAddGroup = vi.fn<() => Promise<boolean>>(async () => true);
    const { rerender } = render(
      createElement(AddSkillGroupForm, { canEdit: true, game: "poe2", onAddGroup }),
    );

    const slotSelect = screen.getByLabelText<HTMLSelectElement>("New group slot");
    expect(screen.queryByRole("option", { name: "Flask 3" })).toBeNull();
    expect(screen.getByRole("option", { name: "Ring 3" })).toBeInstanceOf(HTMLOptionElement);
    expect(screen.getByRole("option", { name: "Charm 1" })).toBeInstanceOf(HTMLOptionElement);
    fireEvent.change(slotSelect, { target: { value: "Charm 1" } });
    expect(slotSelect.value).toBe("Charm 1");

    // Switching game prop while mounted resets incompatible PoE 2 slot to None.
    rerender(createElement(AddSkillGroupForm, { canEdit: true, game: "poe1", onAddGroup }));
    expect(slotSelect.value).toBe("");
    fireEvent.click(screen.getByRole("button", { name: "+ Add Skill Group" }));
    await vi.waitFor(() => {
      expect(onAddGroup).toHaveBeenCalledWith(null, null);
    });
  });
});
