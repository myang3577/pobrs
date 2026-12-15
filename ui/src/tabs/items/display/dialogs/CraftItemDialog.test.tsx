// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Each test renders once, so inline prop objects cost nothing.
/* oxlint-disable react-perf/jsx-no-new-object-as-prop */

import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import type { BaseItemOption } from "../../../../backend/types";
import type { CraftChoice } from "./craft-item";
import { CraftItemDialog } from "./CraftItemDialog";
import { DEFAULT_CRAFT_CHOICE } from "./craft-item";
import { mockBaseItems } from "../../../../backend/mock-build/base-items";

type Create = (rawText: string, editText: boolean) => void;

function renderDialog(choice: CraftChoice = DEFAULT_CRAFT_CHOICE): {
  readonly onChoiceChange: ReturnType<typeof vi.fn<(choice: CraftChoice) => void>>;
  readonly onCreate: ReturnType<typeof vi.fn<Create>>;
} {
  const onChoiceChange = vi.fn<(choice: CraftChoice) => void>();
  const onCreate = vi.fn<Create>();
  const bases: { items: readonly BaseItemOption[]; status: "ready"; error: undefined } = {
    error: undefined,
    items: mockBaseItems("poe1"),
    status: "ready",
  };
  render(
    <CraftItemDialog
      game="poe1"
      bases={bases}
      choice={choice}
      onChoiceChange={onChoiceChange}
      onCreate={onCreate}
      onClose={vi.fn<() => void>()}
    />,
  );
  return { onChoiceChange, onCreate };
}

describe(CraftItemDialog, () => {
  it("has the Rarity, Name, Type, and Base controls of upstream, Rare first", () => {
    renderDialog();
    const rarity = screen.getByLabelText<HTMLSelectElement>("Rarity:");
    expect([...rarity.options].map((option) => option.text)).toStrictEqual([
      "Normal",
      "Magic",
      "Rare",
      "Unique",
      "Relic",
    ]);
    expect(rarity.value).toBe("RARE");
    expect(screen.getByLabelText("Name")).toBeDefined();
    expect(screen.getByLabelText<HTMLSelectElement>("Type:").value).toBe("Amulet");

    fireEvent.change(rarity, { target: { value: "MAGIC" } });
    expect(screen.queryByLabelText("Name")).toBeNull();
  });

  it("creates the item of the chosen base and keeps the choice without the name", () => {
    const { onChoiceChange, onCreate } = renderDialog();
    fireEvent.change(screen.getByLabelText("Name"), { target: { value: "Doom Bite" } });
    fireEvent.change(screen.getByLabelText("Type:"), { target: { value: "Ring" } });
    fireEvent.change(screen.getByLabelText("Base:"), { target: { value: "Steel Ring" } });
    fireEvent.click(screen.getByRole("button", { name: "Create" }));

    expect(onCreate).toHaveBeenCalledWith(
      "Rarity: RARE\nDoom Bite\nSteel Ring\nCrafted: true\nImplicits: 0",
      false,
    );
    expect(onChoiceChange).toHaveBeenCalledWith({
      base: "Steel Ring",
      name: "",
      rarity: "RARE",
      type: "Ring",
    });
  });

  it("asks for a text edit of a new unique", () => {
    const { onCreate } = renderDialog({
      base: "Leather Belt",
      name: "",
      rarity: "UNIQUE",
      type: "Belt",
    });
    fireEvent.click(screen.getByRole("button", { name: "Create" }));
    expect(onCreate).toHaveBeenCalledWith(
      "Rarity: UNIQUE\nNew Item\nLeather Belt\nImplicits: 0",
      true,
    );
  });

  it("aligns Rarity, Type, and Base in a label-control grid with Name beside Rarity", () => {
    renderDialog();
    const dialog = screen.getByRole("dialog", { name: "Craft Item" });
    const fields = dialog.querySelector(".craft-item-fields");
    const rarity = screen.getByLabelText<HTMLSelectElement>("Rarity:");
    const name = screen.getByLabelText<HTMLInputElement>("Name");
    const labels = [...dialog.querySelectorAll(".craft-item-fields > label")].map(
      (label) => label.textContent,
    );
    expect({
      baseInGrid: screen.getByLabelText<HTMLSelectElement>("Base:").parentElement === fields,
      labels,
      modalClass: dialog.classList.contains("craft-item-modal"),
      nameSharesRarityRow: rarity.parentElement === name.parentElement,
      rarityRowClass: rarity.parentElement?.className,
      typeInGrid: screen.getByLabelText<HTMLSelectElement>("Type:").parentElement === fields,
    }).toStrictEqual({
      baseInGrid: true,
      labels: ["Rarity:", "Type:", "Base:"],
      modalClass: true,
      nameSharesRarityRow: true,
      rarityRowClass: "craft-rarity-row",
      typeInGrid: true,
    });
  });
});
