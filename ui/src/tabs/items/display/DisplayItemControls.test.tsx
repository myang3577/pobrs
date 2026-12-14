// Test fixtures mirror Rust Option<T> null payloads and IPC numbers.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements, vitest/max-expects */

import type { BaseItemOption, Game, ItemCraftState } from "../../../backend/types";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { AnointOption } from "../editor-tools/crafting/anoint/tree-notables";
import type { CraftEdit } from "./display-item-fixture";
import { DisplayItemControls } from "./DisplayItemControls";
import { TestControls } from "./display-item-fixture";
import { ringBase } from "../base-picker/base-item-fixture";
import { treeFromNotables } from "../editor-tools/crafting/anoint/tree-notables-fixture";

const SAMPLE_NOTABLES: readonly AnointOption[] = [
  { id: 10, name: "Charisma", stats: ["16% increased Mana Reservation Efficiency of Skills"] },
  { id: 11, name: "Beef", stats: ["+30 to Strength"] },
];

const SAMPLE_BASES: readonly BaseItemOption[] = [ringBase("Opal Ring"), ringBase("Steel Ring")];

type CraftMock = ReturnType<typeof vi.fn<CraftEdit>>;

interface RenderOptions {
  readonly game?: Game;
  readonly itemId?: number;
  readonly craft?: Partial<ItemCraftState>;
  readonly listBaseItems?: (game: Game) => Promise<readonly BaseItemOption[]>;
}

/** The display item controls of a rare ring. Returns the mock of the crafting edit. */
function renderControls(options: RenderOptions = {}): CraftMock {
  const onUpdateCraft = vi.fn<CraftEdit>().mockResolvedValue(true);
  render(
    <TestControls
      game={options.game}
      itemId={options.itemId}
      craft={options.craft}
      listBaseItems={options.listBaseItems}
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
      byName("Item influences"),
      byName("Item quality"),
      byName("Item catalyst"),
    ];
    const all = [...document.querySelectorAll("*")];
    const positions = order.map((element) => all.indexOf(element));
    expect(positions).toStrictEqual(positions.toSorted((left, right) => left - right));
  });

  it("commits rarity, name, and quality on blur or Enter", () => {
    const onUpdateCraft = renderControls({ itemId: 5 });

    fireEvent.change(screen.getByLabelText("Item rarity"), { target: { value: "UNIQUE" } });
    expect(onUpdateCraft).toHaveBeenCalledWith(5, { rarity: "UNIQUE" });

    const nameInput = screen.getByLabelText("Item name");
    fireEvent.change(nameInput, { target: { value: "Storm Coil" } });
    fireEvent.blur(nameInput);
    expect(onUpdateCraft).toHaveBeenCalledWith(5, { name: "Storm Coil" });

    const qualityInput = screen.getByLabelText("Item quality");
    fireEvent.change(qualityInput, { target: { value: "28" } });
    expect(onUpdateCraft).toHaveBeenCalledTimes(2);
    fireEvent.keyDown(qualityInput, { key: "Enter" });
    expect(onUpdateCraft).toHaveBeenCalledWith(5, { quality: 28 });
  });

  it("toggles Corrupted and Mirrored flags on PoE 1 without showing Twice Corrupted", () => {
    const onUpdateCraft = renderControls({ itemId: 5 });

    fireEvent.click(screen.getByRole("checkbox", { name: "Corrupted" }));
    expect(onUpdateCraft).toHaveBeenCalledWith(5, { corrupted: true });
    fireEvent.click(screen.getByRole("checkbox", { name: "Mirrored" }));
    expect(onUpdateCraft).toHaveBeenCalledWith(5, { mirrored: true });
    expect(screen.queryByRole("checkbox", { name: "Twice Corrupted" })).toBeNull();
  });

  it("swaps the base, anoints in the Anoint Item dialog, and removes the anoint", async () => {
    const listBaseItems = vi
      .fn<(game: Game) => Promise<readonly BaseItemOption[]>>()
      .mockResolvedValue(SAMPLE_BASES);
    const onUpdateCraft = renderControls({
      craft: { anoint_slots: 1, base_name: "Onyx Amulet" },
      listBaseItems,
    });

    fireEvent.click(screen.getByRole("button", { name: "Swap base" }));
    const opalButton = await screen.findByRole("button", { name: /Opal Ring/u });
    await act(async () => {
      fireEvent.click(opalButton);
      await Promise.resolve();
    });
    expect(onUpdateCraft).toHaveBeenCalledWith(7, { base_name: "Opal Ring" });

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

  it("edits PoE 1 catalysts, influences, synthesised, and socket colours and links", () => {
    const onUpdateCraft = renderControls({ craft: { catalyst: "Fertile", catalyst_quality: 20 } });

    fireEvent.change(screen.getByLabelText("Item catalyst"), { target: { value: "Prismatic" } });
    expect(onUpdateCraft).toHaveBeenCalledWith(7, { catalyst: "Prismatic", catalyst_quality: 20 });

    fireEvent.click(screen.getByRole("button", { name: "Shaper" }));
    expect(onUpdateCraft).toHaveBeenCalledWith(7, { influences: ["Shaper"] });

    fireEvent.click(screen.getByRole("checkbox", { name: "Synthesised" }));
    expect(onUpdateCraft).toHaveBeenCalledWith(7, { synthesised: true });

    fireEvent.change(byName("Socket 2 colour"), { target: { value: "W" } });
    expect(onUpdateCraft).toHaveBeenCalledWith(7, { sockets: "R-W-B" });
    fireEvent.click(byName("Link sockets 1 and 2"));
    expect(onUpdateCraft).toHaveBeenCalledWith(7, { sockets: "R G-B" });
    fireEvent.click(screen.getByRole("button", { name: "Add socket" }));
    expect(onUpdateCraft).toHaveBeenCalledWith(7, { sockets: "R-G-B B" });
  });

  it("adds and removes tagged custom modifiers", async () => {
    const onUpdateCraft = renderControls();

    fireEvent.change(screen.getByLabelText("New modifier tag"), { target: { value: "crafted" } });
    fireEvent.change(screen.getByLabelText("New modifier text"), {
      target: { value: "+55 to maximum Life" },
    });
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "Add mod" }));
      await Promise.resolve();
    });
    expect(onUpdateCraft).toHaveBeenCalledWith(7, {
      add_mod: { tag: "crafted", text: "+55 to maximum Life" },
    });

    const modList = screen.getByRole("list", { name: "Item modifiers" });
    fireEvent.click(
      within(modList).getByRole("button", { name: /Remove modifier \+10 to Strength/u }),
    );
    expect(onUpdateCraft).toHaveBeenCalledWith(7, { remove_mod_index: 0 });
  });

  it("renders PoE 2 Twice Corrupted, catalysts, and the S and J socket boxes", () => {
    const onUpdateCraft = renderControls({ craft: { sockets: "S S J" }, game: "poe2", itemId: 9 });

    fireEvent.change(screen.getByLabelText("Item catalyst"), { target: { value: "Xoph's" } });
    expect(onUpdateCraft).toHaveBeenCalledWith(9, { catalyst: "Xoph's", catalyst_quality: 20 });
    expect(screen.queryByRole("group", { name: "Item influences" })).toBeNull();

    fireEvent.click(screen.getByRole("checkbox", { name: "Twice Corrupted" }));
    expect(onUpdateCraft).toHaveBeenCalledWith(9, { twice_corrupted: true });

    expect(screen.getByLabelText<HTMLInputElement>("S sockets").value).toBe("2");
    fireEvent.change(screen.getByLabelText("S sockets"), { target: { value: "6" } });
    expect(onUpdateCraft).toHaveBeenCalledWith(9, { sockets: "S S S S S S J" });
    fireEvent.change(screen.getByLabelText("J sockets"), { target: { value: "0" } });
    expect(onUpdateCraft).toHaveBeenCalledWith(9, { sockets: "S S" });
  });
});
