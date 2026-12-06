// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Indexes, zero, one, and geometry or format values read clearer as literals.

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

// Test mocks require async signatures without await; DOM nodes are mutable types.
/* oxlint-disable typescript/prefer-readonly-parameter-types, typescript/require-await */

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
  it("lists socketable slots including Ring 3 in both PoE 1 and PoE 2", async () => {
    const onAddGroup = vi.fn<() => Promise<boolean>>(async () => true);
    const { rerender } = render(
      createElement(AddSkillGroupForm, { canEdit: true, game: "poe2", onAddGroup }),
    );

    const slotSelect = screen.getByLabelText<HTMLSelectElement>("New group slot");
    const poe2Options = [...slotSelect.options].map((option) => option.value);
    expect(poe2Options).toContain("Weapon 1 Swap");
    expect(poe2Options).toContain("Ring 3");
    expect(poe2Options).not.toContain("Charm 1");
    fireEvent.change(slotSelect, { target: { value: "Ring 3" } });

    // PoE 1 also supports Ring 3 in socketable slots (matching upstream SkillsTab).
    rerender(createElement(AddSkillGroupForm, { canEdit: true, game: "poe1", onAddGroup }));
    expect(slotSelect.value).toBe("Ring 3");
    fireEvent.click(screen.getByRole("button", { name: "+ Add Skill Group" }));
    await vi.waitFor(() => {
      expect(onAddGroup).toHaveBeenCalledWith(null, "Ring 3");
    });
  });
});
