// Test fixtures mirror Rust Option<T> null payloads and IPC numbers.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements, vitest/max-expects */

import type { Game, ItemCraftState } from "../../../backend/types";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { AnointOption } from "../editor-tools/crafting/anoint/tree-notables";
import type { CraftEdit } from "./display-item-fixture";
import { DisplayItemControls } from "./DisplayItemControls";
import { TestControls } from "./display-item-fixture";
import { treeFromNotables } from "../editor-tools/crafting/anoint/tree-notables-fixture";

const SAMPLE_NOTABLES: readonly AnointOption[] = [
  { id: 10, name: "Charisma", stats: ["16% increased Mana Reservation Efficiency of Skills"] },
  { id: 11, name: "Beef", stats: ["+30 to Strength"] },
];

type CraftMock = ReturnType<typeof vi.fn<CraftEdit>>;

interface RenderOptions {
  readonly game?: Game;
  readonly itemId?: number;
  readonly craft?: Partial<ItemCraftState>;
}

/** The display item controls of a rare ring. Returns the mock of the crafting edit. */
function renderControls(options: RenderOptions = {}): CraftMock {
  const onUpdateCraft = vi.fn<CraftEdit>().mockResolvedValue(true);
  render(
    <TestControls
      game={options.game}
      itemId={options.itemId}
      craft={options.craft}
      locked={false}
      tree={treeFromNotables(SAMPLE_NOTABLES)}
      onUpdateCraft={onUpdateCraft}
    />,
  );
  return onUpdateCraft;
}

/** The element of the accessible name `name`. */
function byName(name: string): HTMLElement {
  return screen.getByLabelText(name);
}

describe(DisplayItemControls, () => {
  it("shows its sections without a toggle, in the order of upstream", () => {
    renderControls({ craft: { anoint_slots: 1, base_name: "Onyx Amulet" } });
    expect(screen.queryByRole("button", { name: "Craft item" })).toBeNull();
    const order = [
      byName("Socket 1 colour"),
      screen.getByRole("button", { name: "Anoint..." }),
      byName("Influence 1"),
      byName("Item quality"),
      byName("Item catalyst"),
    ];
    const all = [...document.querySelectorAll("*")];
    const positions = order.map((element) => all.indexOf(element));
    expect(positions).toStrictEqual(positions.toSorted((left, right) => left - right));
  });

  it("commits the Quality: box on Enter and has no rarity, name, or +20% control", () => {
    const onUpdateCraft = renderControls({ itemId: 5 });
    expect(screen.getByText("Quality:")).toBeDefined();
    expect(screen.queryByLabelText("Item rarity")).toBeNull();
    expect(screen.queryByLabelText("Item name")).toBeNull();
    expect(screen.queryByRole("button", { name: "Set quality to 20" })).toBeNull();

    const qualityInput = screen.getByLabelText("Item quality");
    fireEvent.change(qualityInput, { target: { value: "28" } });
    expect(onUpdateCraft).not.toHaveBeenCalled();
    fireEvent.keyDown(qualityInput, { key: "Enter" });
    expect(onUpdateCraft).toHaveBeenCalledWith(5, { quality: 28 });
  });

  it("renders Corrupt... and Add Implicit... buttons without Corrupted/Mirrored checkboxes", () => {
    renderControls({
      craft: { can_add_implicit: true, can_corrupt: true, enchant_slots: 1 },
      itemId: 5,
    });

    expect(screen.getByRole("button", { name: "Change Enchantment..." })).toBeDefined();
    expect(screen.getByRole("button", { name: "Corrupt..." })).toBeDefined();
    expect(screen.getByRole("button", { name: "Add Implicit..." })).toBeDefined();
    expect(screen.queryByRole("checkbox", { name: "Corrupted" })).toBeNull();
    expect(screen.queryByRole("checkbox", { name: "Mirrored" })).toBeNull();
    expect(screen.queryByRole("checkbox", { name: "Twice Corrupted" })).toBeNull();
  });

  it("anoints in the Anoint Item dialog and has no base swap", async () => {
    const onUpdateCraft = renderControls({ craft: { anoint_slots: 1, base_name: "Onyx Amulet" } });
    expect(screen.queryByRole("button", { name: "Swap base" })).toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "Anoint..." }));
    const dialog = screen.getByRole("dialog", { name: "Anoint Item" });
    fireEvent.click(within(dialog).getByRole("button", { name: /Charisma/u }));
    await act(async () => {
      fireEvent.click(within(dialog).getByRole("button", { name: "Anoint Charisma" }));
      await Promise.resolve();
    });
    expect(onUpdateCraft).toHaveBeenCalledWith(7, { anoint: { notable: "Charisma", slot: 0 } });
    expect(screen.queryByRole("dialog", { name: "Anoint Item" })).toBeNull();
  });

  it("offers a later anoint only after the ones before it", async () => {
    const onUpdateCraft = renderControls({ craft: { anoint_slots: 3, anoints: ["Beef"] } });
    const buttons = screen.getAllByRole("button", { name: /^Anoint/u });
    expect(buttons.map((button) => button.textContent)).toStrictEqual(["Anoint...", "Anoint 2..."]);

    fireEvent.click(screen.getByRole("button", { name: "Anoint..." }));
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "Remove Beef" }));
      await Promise.resolve();
    });
    expect(onUpdateCraft).toHaveBeenCalledWith(7, { anoint: { notable: null, slot: 0 } });
  });

  it("edits PoE 1 catalysts, influences, and socket colours and links", () => {
    const onUpdateCraft = renderControls({
      craft: { catalyst: "Fertile", catalyst_quality: 20, influences: ["Hunter"] },
    });

    const catalyst = screen.getByLabelText<HTMLSelectElement>("Item catalyst");
    const labels = within(catalyst)
      .getAllByRole("option")
      .map((option) => option.textContent);
    expect(labels.slice(0, 5)).toStrictEqual([
      "Catalyst",
      "Abrasive (Attack)",
      "Accelerating (Speed)",
      "Dextral (Suffix)",
      "Fertile (Life & Mana)",
    ]);
    expect(screen.getByLabelText("Catalyst quality")).toBeDefined();
    fireEvent.change(catalyst, { target: { value: "Prismatic" } });
    expect(onUpdateCraft).toHaveBeenCalledWith(7, { catalyst: "Prismatic", catalyst_quality: 20 });

    const first = screen.getByLabelText<HTMLSelectElement>("Influence 1");
    expect(first.value).toBe("Hunter");
    expect(first.options[0]?.text).toBe("Influence");
    expect(screen.getByLabelText<HTMLSelectElement>("Influence 2").value).toBe("");
    fireEvent.change(screen.getByLabelText("Influence 2"), { target: { value: "Shaper" } });
    expect(onUpdateCraft).toHaveBeenCalledWith(7, { influences: ["Hunter", "Shaper"] });
    fireEvent.change(first, { target: { value: "" } });
    expect(onUpdateCraft).toHaveBeenCalledWith(7, { influences: [] });
    expect(screen.queryByRole("checkbox", { name: "Synthesised" })).toBeNull();

    fireEvent.change(byName("Socket 2 colour"), { target: { value: "W" } });
    expect(onUpdateCraft).toHaveBeenCalledWith(7, { sockets: "R-W-B" });
    fireEvent.click(byName("Link sockets 1 and 2"));
    expect(onUpdateCraft).toHaveBeenCalledWith(7, { sockets: "R G-B" });
    fireEvent.click(screen.getByRole("button", { name: "Add socket" }));
    expect(onUpdateCraft).toHaveBeenCalledWith(7, { sockets: "R-G-B B" });
  });

  it("lists the crafted, Crucible, and custom modifiers, each with Remove", () => {
    const onUpdateCraft = renderControls({
      craft: {
        mods: [
          { tag: "explicit", text: "+10 to Strength" },
          { tag: "crafted", text: "+20 to Dexterity" },
          { tag: "crucible", text: "+5% to Fire Resistance" },
          { tag: "custom", text: "+55 to maximum Life" },
          { tag: "enchant", text: "Allocates Beef" },
        ],
      },
    });
    const modList = screen.getByRole("list", { name: "Custom modifiers" });
    expect(
      within(modList)
        .getAllByRole("listitem")
        .map((row) => row.textContent),
    ).toStrictEqual([
      "RemoveCrafted:+20 to Dexterity",
      "RemoveCrucible:+5% to Fire Resistance",
      "RemoveCustom:+55 to maximum Life",
    ]);
    fireEvent.click(within(modList).getByRole("button", { name: "Remove +55 to maximum Life" }));
    expect(onUpdateCraft).toHaveBeenCalledWith(7, { remove_mod_index: 3 });
    expect(screen.getByRole("button", { name: "Add modifier..." })).toBeDefined();
  });

  it("renders PoE 2 Corrupt..., catalysts, and the S and J socket boxes without Add Implicit...", () => {
    const onUpdateCraft = renderControls({
      craft: {
        can_add_implicit: false,
        can_corrupt: true,
        influence_options: [],
        sockets: "S S J",
      },
      game: "poe2",
      itemId: 9,
    });

    fireEvent.change(screen.getByLabelText("Item catalyst"), { target: { value: "Xoph's" } });
    expect(onUpdateCraft).toHaveBeenCalledWith(9, { catalyst: "Xoph's", catalyst_quality: 20 });
    expect(screen.queryByRole("group", { name: "Influence controls" })).toBeNull();
    expect(screen.getByRole("button", { name: "Corrupt..." })).toBeDefined();
    expect(screen.queryByRole("button", { name: "Add Implicit..." })).toBeNull();
    expect(screen.queryByRole("checkbox", { name: "Twice Corrupted" })).toBeNull();

    expect(screen.getByLabelText<HTMLInputElement>("S sockets").value).toBe("2");
    fireEvent.change(screen.getByLabelText("S sockets"), { target: { value: "6" } });
    expect(onUpdateCraft).toHaveBeenCalledWith(9, { sockets: "S S S S S S J" });
    fireEvent.change(screen.getByLabelText("J sockets"), { target: { value: "0" } });
    expect(onUpdateCraft).toHaveBeenCalledWith(9, { sockets: "S S" });
  });
});
