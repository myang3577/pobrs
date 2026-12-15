// Test fixtures mirror Rust Option<T> null payloads and IPC numbers.
/* oxlint-disable eslint/no-magic-numbers */

import type { CorruptItemRequest, Game, ItemCorruptOptions } from "../../../../../backend/types";
import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, screen, within } from "@testing-library/react";
import { clickAndFlush, renderWithItemCards, selectOptionValues } from "../mod-dialog-test-support";
import { CorruptButton } from "./CorruptButton";
import type { ItemCardSource } from "../../../card/computed/item-cards";

afterEach(cleanup);

function poe1CorruptOptions(): ItemCorruptOptions {
  const labels = Array.from(
    { length: 45 },
    (_unused, idx) => `+${39 + Math.round(idx / 2)} to maximum Life`,
  );
  return {
    can_roll_ranges: true,
    default_source: "Corrupted",
    roll_ranges: [{ current: 1, explicit_index: 0, labels }],
    sources: [
      {
        downside_mods: [],
        implicits_locked: false,
        mods: [
          {
            affix_type: "corrupted",
            group: "Life",
            id: "Life1",
            label: "+(20-30) to maximum Life",
            level: 1,
            lines: ["+(20-30) to maximum Life"],
          },
          {
            affix_type: "corrupted",
            group: "Life",
            id: "Life2",
            label: "+(31-40) to maximum Life",
            level: 50,
            lines: ["+(31-40) to maximum Life"],
          },
          {
            affix_type: "corrupted",
            group: "Res",
            id: "Res1",
            label: "+10% to all Elemental Resistances",
            level: 1,
            lines: ["+10% to all Elemental Resistances"],
          },
        ],
        slot_count: 2,
        source: "Corrupted",
      },
      {
        downside_mods: [
          {
            affix_type: "scourge_downside",
            group: "NegFire",
            id: "Down1",
            label: "-15% to Fire Resistance",
            level: 1,
            lines: ["-15% to Fire Resistance"],
          },
        ],
        implicits_locked: false,
        mods: [
          {
            affix_type: "scourge_upside",
            group: "Str",
            id: "Up1",
            label: "+15 to Strength",
            level: 1,
            lines: ["+15 to Strength"],
          },
        ],
        slot_count: 4,
        source: "Scourge",
      },
    ],
  };
}

async function openCorruptDialog(input: {
  readonly game: Game;
  readonly itemId: number;
  readonly options: ItemCorruptOptions;
  readonly title: string;
}): Promise<{
  readonly dialog: HTMLElement;
  readonly onCorrupt: ReturnType<
    typeof vi.fn<(itemId: number, request: CorruptItemRequest) => Promise<boolean>>
  >;
}> {
  const onCorrupt = vi
    .fn<(itemId: number, request: CorruptItemRequest) => Promise<boolean>>()
    .mockResolvedValue(true);
  renderWithItemCards(
    <CorruptButton
      game={input.game}
      itemId={input.itemId}
      loaded
      disabled={false}
      onCorrupt={onCorrupt}
    />,
    {
      corruptItemPreview: vi
        .fn<NonNullable<ItemCardSource["corruptItemPreview"]>>()
        .mockResolvedValue("Rarity: UNIQUE\nHelm\nHubris Circlet\nCorrupted"),
      corruptModPreviews: vi
        .fn<NonNullable<ItemCardSource["corruptModPreviews"]>>()
        .mockResolvedValue({ slot: "Helmet", texts: [] }),
      itemCorruptOptions: vi
        .fn<NonNullable<ItemCardSource["itemCorruptOptions"]>>()
        .mockResolvedValue(input.options),
    },
  );
  await clickAndFlush(screen.getByRole("button", { name: "Corrupt..." }));
  return { dialog: screen.getByRole("dialog", { name: input.title }), onCorrupt };
}

describe("corruptButton and CorruptItemDialog", () => {
  it("enforces group exclusion and submits PoE 1 corrupted implicits", async () => {
    const { dialog, onCorrupt } = await openCorruptDialog({
      game: "poe1",
      itemId: 5,
      options: poe1CorruptOptions(),
      title: "Corrupt Item",
    });
    const imp1 = within(dialog).getByLabelText<HTMLSelectElement>("Implicit #1:");
    const imp2 = within(dialog).getByLabelText<HTMLSelectElement>("Implicit #2:");
    fireEvent.change(imp1, { target: { value: "Life1" } });
    expect(selectOptionValues(imp2)).toStrictEqual(["", "Res1"]);
    fireEvent.change(imp2, { target: { value: "Res1" } });
    await clickAndFlush(within(dialog).getByRole("button", { name: "Corrupt" }));
    expect(onCorrupt).toHaveBeenCalledWith(5, {
      affix_ids: ["Life1", "Res1"],
      mode: "implicits",
      source: "Corrupted",
    });
  });

  it("switches to PoE 1 Roll Ranges and submits scaled explicit ranges", async () => {
    const { dialog, onCorrupt } = await openCorruptDialog({
      game: "poe1",
      itemId: 5,
      options: poe1CorruptOptions(),
      title: "Corrupt Item",
    });
    const tabs = within(within(dialog).getByRole("tablist", { name: "Corrupt mode" })).getAllByRole(
      "tab",
    );
    expect(tabs.map((tab) => [tab.textContent, tab.getAttribute("aria-selected")])).toStrictEqual([
      ["Implicits", "true"],
      ["Roll Ranges", "false"],
    ]);
    fireEvent.click(within(dialog).getByRole("tab", { name: "Roll Ranges" }));
    expect(tabs.map((tab) => tab.getAttribute("aria-selected"))).toStrictEqual(["false", "true"]);
    fireEvent.change(within(dialog).getByRole("slider"), { target: { value: "122" } });
    expect(within(dialog).getByText("1.22")).toBeDefined();
    await clickAndFlush(within(dialog).getByRole("button", { name: "Corrupt" }));
    expect(onCorrupt).toHaveBeenCalledWith(5, {
      mode: "roll_ranges",
      roll_ranges: [{ explicit_index: 0, value: 1.22 }],
    });
  });

  it("renders PoE 2 Corrupted Item with Enchants, Enchant #1..N, and Corrupted button", async () => {
    const options: ItemCorruptOptions = {
      can_roll_ranges: true,
      default_source: "Corrupted",
      roll_ranges: [],
      sources: [
        {
          downside_mods: [],
          implicits_locked: false,
          mods: [
            {
              affix_type: "corrupted",
              group: "Spirit",
              id: "Poe2Spirit",
              label: "+10 to Spirit",
              level: 1,
              lines: ["+10 to Spirit"],
            },
          ],
          slot_count: 2,
          source: "Corrupted",
        },
      ],
    };
    const { dialog, onCorrupt } = await openCorruptDialog({
      game: "poe2",
      itemId: 8,
      options,
      title: "Corrupted Item",
    });
    expect(
      within(dialog).getByRole("tab", { name: "Enchants" }).getAttribute("aria-selected"),
    ).toBe("true");
    expect(
      within(dialog).getByRole("tab", { name: "Roll Ranges" }).getAttribute("aria-selected"),
    ).toBe("false");
    fireEvent.change(within(dialog).getByLabelText("Enchant #1:"), {
      target: { value: "Poe2Spirit" },
    });
    await clickAndFlush(within(dialog).getByRole("button", { name: "Corrupted" }));
    expect(onCorrupt).toHaveBeenCalledWith(8, {
      affix_ids: ["Poe2Spirit", ""],
      mode: "implicits",
      source: "Corrupted",
    });
  });
});
