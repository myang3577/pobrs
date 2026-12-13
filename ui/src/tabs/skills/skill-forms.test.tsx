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
  it("clamps the integer fields and leaves an empty level to the Gem Options", async () => {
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
      expect(addGemSpy).toHaveBeenCalledWith({ groupIndex: 0, nameSpec: "Grace", quality: 0 });
    });
  });
});

describe("add skill group form", () => {
  it("lists socketable slots including weapon swaps and Ring 3 without Set 3 in PoE 1", async () => {
    const onAddGroup = vi.fn<() => Promise<boolean>>(async () => true);
    render(createElement(AddSkillGroupForm, { canEdit: true, game: "poe1", onAddGroup }));

    const slotSelect = screen.getByLabelText<HTMLSelectElement>("New group slot");
    const options = [...slotSelect.options].map((option) => option.value);
    expect(options).toStrictEqual(expect.arrayContaining(["Weapon 1 Swap", "Ring 3"]));
    expect(
      ["Weapon 1 Set 3", "Weapon 2 Set 3", "Charm 1", "Flask 1"].filter((slot) =>
        options.includes(slot),
      ),
    ).toStrictEqual([]);
    fireEvent.change(slotSelect, { target: { value: "Ring 3" } });
    fireEvent.click(screen.getByRole("button", { name: "+ Add Skill Group" }));
    await vi.waitFor(() => {
      expect(onAddGroup).toHaveBeenCalledWith(null, "Ring 3");
    });
  });

  it("includes Set 3 weapon slots in PoE 2", () => {
    const onAddGroup = vi.fn<() => Promise<boolean>>(async () => true);
    render(createElement(AddSkillGroupForm, { canEdit: true, game: "poe2", onAddGroup }));

    const slotSelect = screen.getByLabelText<HTMLSelectElement>("New group slot");
    const options = [...slotSelect.options].map((option) => option.value);
    expect(options).toContain("Weapon 1 Set 3");
    expect(options).toContain("Weapon 2 Set 3");
  });
});
