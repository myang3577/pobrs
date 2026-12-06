// Test fixtures mirror Rust Option<T> null payloads and IPC numbers.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

import type {
  BaseItemOption,
  Game,
  ItemCraftPatch,
  ItemCraftState,
} from "../../../../backend/types";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { AnointOption } from "./anoint/tree-notables";
import { ItemCraftWorkbench } from "./ItemCraftWorkbench";
import { treeNotablesOf } from "./anoint/tree-notables";

function makeCraftState(overrides: Partial<ItemCraftState> = {}): ItemCraftState {
  return {
    anoint: null,
    base_name: "Steel Ring",
    can_anoint: false,
    can_catalyst: true,
    can_influence: true,
    can_socket: true,
    catalyst: null,
    catalyst_quality: null,
    corrupted: false,
    influences: [],
    mirrored: false,
    mods: [{ tag: "explicit", text: "+10 to Strength" }],
    name: "Doom Bite",
    quality: 10,
    rarity: "RARE",
    sockets: "R-G-B",
    synthesised: false,
    twice_corrupted: false,
    ...overrides,
  };
}

const SAMPLE_NOTABLES: readonly AnointOption[] = [
  { id: 10, name: "Charisma", stats: ["16% increased Mana Reservation Efficiency of Skills"] },
  { id: 11, name: "Beef", stats: ["+30 to Strength"] },
];

const SAMPLE_BASES: readonly BaseItemOption[] = [
  { default_slot: "Ring 1", item_type: "Ring", name: "Opal Ring", req_level: 80, sub_type: null },
  { default_slot: "Ring 1", item_type: "Ring", name: "Steel Ring", req_level: 80, sub_type: null },
];

type CraftMock = ReturnType<
  typeof vi.fn<(itemId: number, patch: ItemCraftPatch) => Promise<boolean>>
>;

interface RenderOptions {
  readonly game?: Game;
  readonly itemId?: number;
  readonly open?: boolean;
  readonly craft?: Partial<ItemCraftState>;
  readonly listBaseItems?: (game: Game) => Promise<readonly BaseItemOption[]>;
}

function renderWorkbench(options: RenderOptions = {}): CraftMock {
  const onUpdateCraft = vi
    .fn<(itemId: number, patch: ItemCraftPatch) => Promise<boolean>>()
    .mockResolvedValue(true);
  render(
    <ItemCraftWorkbench
      game={options.game ?? "poe1"}
      loaded
      itemId={options.itemId ?? 7}
      craftState={makeCraftState(options.craft)}
      notables={SAMPLE_NOTABLES}
      listBaseItems={options.listBaseItems}
      disabled={false}
      open={options.open}
      onUpdateCraft={onUpdateCraft}
    />,
  );
  return onUpdateCraft;
}

describe(ItemCraftWorkbench, () => {
  it("expands on toggle and commits rarity, name, and quality on blur or Enter", () => {
    const onUpdateCraft = renderWorkbench({ itemId: 5 });

    expect(screen.queryByLabelText("Item rarity")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Craft item" }));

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
    const onUpdateCraft = renderWorkbench({ itemId: 5, open: true });

    fireEvent.click(screen.getByRole("checkbox", { name: "Corrupted" }));
    expect(onUpdateCraft).toHaveBeenCalledWith(5, { corrupted: true });
    fireEvent.click(screen.getByRole("checkbox", { name: "Mirrored" }));
    expect(onUpdateCraft).toHaveBeenCalledWith(5, { mirrored: true });
    expect(screen.queryByRole("checkbox", { name: "Twice Corrupted" })).toBeNull();
  });

  it("supports base swap and searchable anoint picker with clear", async () => {
    const listBaseItems = vi
      .fn<(game: Game) => Promise<readonly BaseItemOption[]>>()
      .mockResolvedValue(SAMPLE_BASES);
    const onUpdateCraft = renderWorkbench({
      craft: { anoint: "Beef", base_name: "Onyx Amulet", can_anoint: true },
      listBaseItems,
      open: true,
    });

    fireEvent.click(screen.getByRole("button", { name: "Swap base" }));
    const opalButton = await screen.findByRole("button", { name: /Opal Ring/u });
    await act(async () => {
      fireEvent.click(opalButton);
      await Promise.resolve();
    });
    expect(onUpdateCraft).toHaveBeenCalledWith(7, { base_name: "Opal Ring" });

    fireEvent.change(screen.getByLabelText("Search anoint notable"), {
      target: { value: "Charisma" },
    });
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: /Charisma/u }));
      await Promise.resolve();
    });
    expect(onUpdateCraft).toHaveBeenCalledWith(7, { anoint: "Charisma" });

    fireEvent.click(screen.getByRole("button", { name: "Clear anoint" }));
    expect(onUpdateCraft).toHaveBeenCalledWith(7, { anoint: null });
  });

  it("edits PoE 1 catalysts, influences, synthesised, and sockets presets", () => {
    const onUpdateCraft = renderWorkbench({
      craft: { catalyst: "Fertile", catalyst_quality: 20 },
      open: true,
    });

    fireEvent.change(screen.getByLabelText("Item catalyst"), { target: { value: "Prismatic" } });
    expect(onUpdateCraft).toHaveBeenCalledWith(7, { catalyst: "Prismatic", catalyst_quality: 20 });

    fireEvent.click(screen.getByRole("button", { name: "Shaper" }));
    expect(onUpdateCraft).toHaveBeenCalledWith(7, { influences: ["Shaper"] });

    fireEvent.click(screen.getByRole("checkbox", { name: "Synthesised" }));
    expect(onUpdateCraft).toHaveBeenCalledWith(7, { synthesised: true });

    fireEvent.click(screen.getByRole("button", { name: "Set sockets 6L" }));
    expect(onUpdateCraft).toHaveBeenCalledWith(7, { sockets: "R-G-B-R-G-B" });
  });

  it("adds and removes tagged custom modifiers", async () => {
    const onUpdateCraft = renderWorkbench({ open: true });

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

  it("renders PoE 2 Twice Corrupted and Rune Sockets and hides PoE 1 catalysts/influences", () => {
    const onUpdateCraft = renderWorkbench({
      craft: { sockets: "S S" },
      game: "poe2",
      itemId: 9,
      open: true,
    });

    expect(screen.queryByLabelText("Item catalyst")).toBeNull();
    expect(screen.queryByRole("group", { name: "Item influences" })).toBeNull();

    fireEvent.click(screen.getByRole("checkbox", { name: "Twice Corrupted" }));
    expect(onUpdateCraft).toHaveBeenCalledWith(9, { twice_corrupted: true });

    fireEvent.change(screen.getByLabelText("PoE 2 rune socket count"), { target: { value: "3" } });
    expect(onUpdateCraft).toHaveBeenCalledWith(9, { sockets: "S S S" });
  });

  it("filters tree notables to non-ascendancy notables sorted by name", () => {
    const notables = treeNotablesOf({
      edges: [],
      nodes: [
        {
          ascendancy: false,
          ascendancy_name: null,
          id: 1,
          kind: "notable",
          mastery_effects: [],
          name: "Zephyr",
          stats: ["+10 to Dexterity"],
          x: 0,
          y: 0,
        },
        {
          ascendancy: true,
          ascendancy_name: "Juggernaut",
          id: 2,
          kind: "notable",
          mastery_effects: [],
          name: "Unstoppable",
          stats: [],
          x: 0,
          y: 0,
        },
        {
          ascendancy: false,
          ascendancy_name: null,
          id: 3,
          kind: "keystone",
          mastery_effects: [],
          name: "Resolute Technique",
          stats: [],
          x: 0,
          y: 0,
        },
        {
          ascendancy: false,
          ascendancy_name: null,
          id: 4,
          kind: "notable",
          mastery_effects: [],
          name: "Beef",
          stats: ["+30 to Strength"],
          x: 0,
          y: 0,
        },
      ],
      version: "3_30",
    });
    expect(notables.map((node) => node.name)).toStrictEqual(["Beef", "Zephyr"]);
  });

  it("prefers notables with oil/emotion recipes when the tree exposes recipe metadata", () => {
    const notables = treeNotablesOf({
      edges: [],
      nodes: [
        {
          ascendancy: false,
          ascendancy_name: null,
          id: 1,
          kind: "notable",
          mastery_effects: [],
          name: "Anointable Notable",
          recipe: ["ClearOil", "ClearOil", "ClearOil"],
          stats: ["+10 to Strength"],
          x: 0,
          y: 0,
        },
        {
          ascendancy: false,
          ascendancy_name: null,
          id: 2,
          kind: "notable",
          mastery_effects: [],
          name: "Cluster Only Notable",
          recipe: [],
          stats: ["+20 to Strength"],
          x: 0,
          y: 0,
        },
      ],
      version: "3_30",
    });
    expect(notables.map((node) => node.name)).toStrictEqual(["Anointable Notable"]);
  });
});
