// Test fixtures mirror Rust Option<T> null payloads and IPC numbers.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements, react-perf/jsx-no-new-object-as-prop */
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  ItemControlsMeta,
  ItemCraftPatch,
  ItemCraftState,
  ItemView,
} from "../../../../backend/types";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { AnointOption } from "./anoint/tree-notables";
import type { ItemControlHandlers } from "../../ItemControls";
import { ItemCraftWorkbench } from "./ItemCraftWorkbench";
import { ItemEditor } from "../../ItemEditor";
import { createDeferred } from "../../../../testing/test-support";
import { treeFromNotables } from "./anoint/tree-notables-fixture";

const NOTABLES: readonly AnointOption[] = [{ id: 1, name: "Beef", stats: ["+30 to Strength"] }];

const EMPTY_CONTROLS: ItemControlsMeta = {
  alt_variants: [],
  base_variant: null,
  compatible_runes: [],
  has_alt_variants: false,
  has_base_variants: false,
  rollable_mods: [],
  rune_sockets: 0,
  runes: [],
  selected_variant: null,
  uses_variant_groups: false,
  variant_options: [],
  version: null,
};

function craftOf(overrides: Partial<ItemCraftState> = {}): ItemCraftState {
  return {
    anoint_slots: 0,
    anoints: [],
    base_lines: [],
    base_name: "Steel Ring",
    can_catalyst: true,
    can_influence: true,
    can_socket: true,
    catalyst: "Fertile",
    catalyst_quality: 10,
    cluster: null,
    corrupted: false,
    foulborn: [],
    influences: [],
    mirrored: false,
    mods: [],
    name: "Doom Bite",
    quality: 12,
    rarity: "RARE",
    sockets: "R-G-B",
    synthesised: false,
    twice_corrupted: false,
    ...overrides,
  };
}

function renderWorkbench(
  overrides: Partial<ItemCraftState>,
  onUpdateCraft = vi
    .fn<(itemId: number, patch: ItemCraftPatch) => Promise<boolean>>()
    .mockResolvedValue(true),
): ReturnType<typeof render> {
  return render(
    <ItemCraftWorkbench
      game="poe1"
      loaded
      itemId={1}
      craftState={craftOf(overrides)}
      tree={treeFromNotables(NOTABLES)}
      disabled={false}
      open
      onUpdateCraft={onUpdateCraft}
    />,
  );
}

function presentLabels(): readonly string[] {
  return ["Anoint notable", "Catalyst controls", "Influence controls", "Socket controls"].filter(
    (label) => screen.queryByLabelText(label) !== null,
  );
}

describe("itemCraftWorkbench capability gates and rejected-edit reverts", () => {
  it("gates Anoint, Catalyst, Influence, and Socket controls by item capabilities", () => {
    const body = renderWorkbench({
      anoint_slots: 0,
      base_name: "Astral Plate",
      can_catalyst: false,
    });
    expect(presentLabels()).toStrictEqual(["Influence controls", "Socket controls"]);
    body.unmount();

    const jewel = renderWorkbench({
      anoint_slots: 0,
      base_name: "Cobalt Jewel",
      can_catalyst: false,
      can_influence: false,
      can_socket: false,
    });
    expect(presentLabels()).toStrictEqual([]);
    jewel.unmount();

    renderWorkbench({
      anoint_slots: 1,
      base_name: "Onyx Amulet",
      can_catalyst: true,
      can_influence: true,
      can_socket: false,
    });
    expect(presentLabels()).toStrictEqual([
      "Anoint notable",
      "Catalyst controls",
      "Influence controls",
    ]);
  });

  it("reverts name, quality, catalyst quality, and sockets drafts when the backend rejects", async () => {
    const reject = vi
      .fn<(itemId: number, patch: ItemCraftPatch) => Promise<boolean>>()
      .mockResolvedValue(false);
    renderWorkbench({}, reject);

    const nameInput = screen.getByLabelText<HTMLInputElement>("Item name");
    fireEvent.change(nameInput, { target: { value: "Bad Name" } });
    await act(async () => {
      fireEvent.blur(nameInput);
      await Promise.resolve();
    });

    const qualityInput = screen.getByLabelText<HTMLInputElement>("Item quality");
    fireEvent.change(qualityInput, { target: { value: "25" } });
    await act(async () => {
      fireEvent.blur(qualityInput);
      await Promise.resolve();
    });

    const catalystQuality = screen.getByLabelText<HTMLInputElement>("Catalyst quality");
    fireEvent.change(catalystQuality, { target: { value: "20" } });
    await act(async () => {
      fireEvent.blur(catalystQuality);
      await Promise.resolve();
    });

    const socketsInput = screen.getByLabelText<HTMLInputElement>("Item sockets");
    fireEvent.change(socketsInput, { target: { value: "INVALID" } });
    await act(async () => {
      fireEvent.blur(socketsInput);
      await Promise.resolve();
    });
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "Set sockets 6L" }));
      await Promise.resolve();
    });

    expect([
      nameInput.value,
      qualityInput.value,
      catalystQuality.value,
      socketsInput.value,
    ]).toStrictEqual(["Doom Bite", "12", "10", "R-G-B"]);
  });
});

describe("equipped ItemEditor in-flight lock", () => {
  it("blocks double-click Remove and rapid Influence toggles while an edit is pending", async () => {
    const first = createDeferred<boolean>();
    const second = createDeferred<boolean>();
    const handleUpdateItemCraft = vi
      .fn<(itemId: number, patch: ItemCraftPatch) => Promise<boolean>>()
      .mockReturnValueOnce(first.promise)
      .mockReturnValueOnce(second.promise);
    const controlHandlers: ItemControlHandlers = {
      handleSetItemModRange: vi.fn<ItemControlHandlers["handleSetItemModRange"]>(),
      handleSetItemRune: vi.fn<ItemControlHandlers["handleSetItemRune"]>(),
      handleSetItemVariant: vi.fn<ItemControlHandlers["handleSetItemVariant"]>(),
      handleUpdateItemCraft,
    };
    const item: ItemView = {
      active: true,
      craft_state: craftOf({
        mods: [
          { tag: "explicit", text: "+10 to Strength" },
          { tag: "explicit", text: "+50 to maximum Life" },
        ],
      }),
      id: 1,
      raw: "Rarity: RARE\nDoom Bite\nSteel Ring\n+10 to Strength\n+50 to maximum Life",
      slot: "Ring 1",
      title: "Doom Bite",
    };
    render(
      <ItemEditor
        buildRevision={1}
        game="poe1"
        item={item}
        controls={EMPTY_CONTROLS}
        controlHandlers={controlHandlers}
        craftOpen
        onPreview={undefined}
        onSave={vi
          .fn<(slot: string, rawText: string) => Promise<boolean>>()
          .mockResolvedValue(true)}
      />,
    );

    const removeBtn = screen.getByRole<HTMLButtonElement>("button", {
      name: "Remove modifier +10 to Strength",
    });
    fireEvent.click(removeBtn);
    fireEvent.click(removeBtn);
    expect([removeBtn.disabled, handleUpdateItemCraft.mock.calls]).toStrictEqual([
      true,
      [[1, { remove_mod_index: 0 }]],
    ]);

    await act(async () => {
      first.resolve(true);
      await first.promise;
    });

    const shaperBtn = screen.getByRole<HTMLButtonElement>("button", { name: "Shaper" });
    const elderBtn = screen.getByRole<HTMLButtonElement>("button", { name: "Elder" });
    fireEvent.click(shaperBtn);
    fireEvent.click(elderBtn);
    expect([elderBtn.disabled, handleUpdateItemCraft.mock.calls]).toStrictEqual([
      true,
      [
        [1, { remove_mod_index: 0 }],
        [1, { influences: ["Shaper"] }],
      ],
    ]);

    await act(async () => {
      second.resolve(true);
      await second.promise;
    });
  });
});
