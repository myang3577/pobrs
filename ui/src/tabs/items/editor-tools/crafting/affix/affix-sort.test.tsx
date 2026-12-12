// Stat changes read clearer as literals; the backend mocks answer at once.
/* oxlint-disable eslint/no-magic-numbers, typescript/require-await */

import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { AffixPicker } from "./AffixPicker";
import type { ItemCardSource } from "../../../card/computed/item-cards";
import { ItemCardsProvider } from "../../../card/computed/ItemCardsProvider";
import { SAMPLE_POOL } from "./affix-picker-fixture";
import { parseMockItemCraftState } from "../../../../../backend/mock-build/item-controls";

const RAW = "Rarity: RARE\nDoom Bite\nSteel Ring\n+15 to Strength";
const CHANGES: Readonly<Record<string, number>> = { MasterLife3: 10, Strength8: 50 };
const NO_CARDS: ItemCardSource["cards"] = {};

function previewText(tierId: string): string {
  return `${RAW}\n${tierId}`;
}

function renderSortedPicker(): {
  readonly compareItem: ReturnType<typeof vi.fn<ItemCardSource["compareItem"]>>;
} {
  const compareItem = vi.fn<ItemCardSource["compareItem"]>().mockResolvedValue([
    {
      change: "equip",
      deltas: [
        {
          after: 140,
          before: 100,
          delta: 40,
          improved: true,
          line: "+40 Total Life (+40%)",
          stat: "Life",
        },
      ],
      replaced: "Doom Bite",
      slot: "Ring 1",
    },
  ]);
  render(
    <ItemCardsProvider
      cards={NO_CARDS}
      compareItem={compareItem}
      itemAffixPreviews={vi
        .fn<ItemCardSource["itemAffixPreviews"]>()
        .mockImplementation(async (_itemId, affixIds) => ({
          slot: "Ring 1",
          texts: affixIds.map((id) => previewText(id)),
        }))}
      itemCard={vi.fn<ItemCardSource["itemCard"]>().mockRejectedValue(new Error("no card"))}
      rankItems={vi
        .fn<ItemCardSource["rankItems"]>()
        .mockImplementation(async (_stat, texts) =>
          texts.map((text) => CHANGES[text.split("\n").at(-1) ?? ""] ?? 1),
        )}
      revision={1}
      onToggleLine={vi.fn<ItemCardSource["onToggleLine"]>()}
    >
      <AffixPicker
        game="poe1"
        loaded
        buildRevision={1}
        itemId={1}
        craftState={parseMockItemCraftState("poe1", RAW)}
        disabled={false}
        open
        availableItemAffixes={vi
          .fn<() => Promise<typeof SAMPLE_POOL>>()
          .mockResolvedValue(SAMPLE_POOL)}
        onApplyAffix={vi.fn<() => Promise<boolean>>().mockResolvedValue(true)}
      />
    </ItemCardsProvider>,
  );
  return { compareItem };
}

function addButtonLabels(): readonly string[] {
  const list = screen.getByRole("list", { name: "Available affixes" });
  return within(list)
    .getAllByRole("button")
    .map((button) => button.getAttribute("aria-label") ?? "");
}

describe("affix sort and hover compare", () => {
  it("sorts the affix groups by the change of the chosen stat", async () => {
    renderSortedPicker();
    await screen.findByRole("list", { name: "Available affixes" });
    expect(addButtonLabels()[0]).toBe("Add +(100-109) to maximum Life");

    fireEvent.change(screen.getByLabelText("Modifier sorting"), { target: { value: "Life" } });

    await vi.waitFor(() => {
      expect(addButtonLabels()).toStrictEqual([
        "Add +(43-50) to Strength",
        "Add +(45-55) to maximum Life",
        "Add +(100-109) to maximum Life",
      ]);
    });
  });

  it("compares the item with the hovered affix in its slot", async () => {
    const { compareItem } = renderSortedPicker();
    fireEvent.focus(await screen.findByLabelText("Tier for +(100-109) to maximum Life"));

    await vi.waitFor(() => {
      expect(compareItem).toHaveBeenCalledWith({ text: previewText("IncreasedLife9") }, "Ring 1");
    });
    await expect(screen.findByText("+40 Total Life (+40%)")).resolves.toBeDefined();
  });
});
