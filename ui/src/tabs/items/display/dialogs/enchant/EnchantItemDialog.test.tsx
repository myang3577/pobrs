// Test fixtures mirror Rust Option<T> null payloads and IPC numbers.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers, unicorn/no-null */

import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, screen, within } from "@testing-library/react";
import { clickAndFlush, renderWithItemCards, selectOptionValues } from "../mod-dialog-test-support";
import { EnchantButtons } from "./EnchantButtons";
import type { ItemCardSource } from "../../../card/computed/item-cards";
import type { ItemEnchantmentCatalog } from "../../../../../backend/types";

afterEach(cleanup);

const HELMET_CATALOG: ItemEnchantmentCatalog = {
  skills: [
    {
      skill: "Arc",
      sources: [
        { label: "Eternal Labyrinth", lines: ["15% increased Arc Damage"], source_id: "ENDGAME" },
      ],
      used_in_build: false,
    },
    {
      skill: "Fireball",
      sources: [
        {
          label: "Eternal Labyrinth",
          lines: ["40% increased Fireball Damage"],
          source_id: "ENDGAME",
        },
        {
          label: "Merciless Labyrinth",
          lines: ["25% increased Fireball Damage"],
          source_id: "MERCILESS",
        },
      ],
      used_in_build: true,
    },
  ],
  sources: [],
};

async function openEnchantDialog(input: {
  readonly buttonName: string;
  readonly catalog: ItemEnchantmentCatalog;
  readonly enchantCount: number;
  readonly itemId: number;
  readonly slotCount: number;
}): Promise<{
  readonly dialog: HTMLElement;
  readonly onEnchant: ReturnType<
    typeof vi.fn<(itemId: number, slot: number, line: string | null) => Promise<boolean>>
  >;
}> {
  const onEnchant = vi
    .fn<(itemId: number, slot: number, line: string | null) => Promise<boolean>>()
    .mockResolvedValue(true);
  renderWithItemCards(
    <EnchantButtons
      itemId={input.itemId}
      slotCount={input.slotCount}
      enchantCount={input.enchantCount}
      loaded
      disabled={false}
      onEnchant={onEnchant}
    />,
    {
      enchantItemPreviews: vi
        .fn<NonNullable<ItemCardSource["enchantItemPreviews"]>>()
        .mockResolvedValue({ slot: "Helmet", texts: ["Rarity: RARE\nHelm\nHubris Circlet"] }),
      itemEnchantments: vi
        .fn<NonNullable<ItemCardSource["itemEnchantments"]>>()
        .mockResolvedValue(input.catalog),
    },
  );
  await clickAndFlush(screen.getByRole("button", { name: input.buttonName }));
  return { dialog: screen.getByRole("dialog", { name: "Enchant Item" }), onEnchant };
}

describe("enchantButtons and EnchantItemDialog", () => {
  it("filters helmet enchantments to build skills and toggles All skills", async () => {
    const { dialog, onEnchant } = await openEnchantDialog({
      buttonName: "Change Enchantment...",
      catalog: HELMET_CATALOG,
      enchantCount: 1,
      itemId: 7,
      slotCount: 2,
    });
    const skillSelect = within(dialog).getByLabelText<HTMLSelectElement>("Skill:");
    expect(selectOptionValues(skillSelect)).toStrictEqual(["Fireball"]);

    const allSkills = within(dialog).getByLabelText<HTMLInputElement>("All skills:");
    expect(allSkills.checked).toBe(false);
    fireEvent.click(allSkills);
    expect(selectOptionValues(skillSelect)).toStrictEqual(["Arc", "Fireball"]);

    fireEvent.change(skillSelect, { target: { value: "Fireball" } });
    fireEvent.change(within(dialog).getByLabelText("Source:"), { target: { value: "MERCILESS" } });
    await clickAndFlush(within(dialog).getByRole("button", { name: "Enchant" }));
    expect(onEnchant).toHaveBeenCalledWith(7, 0, "25% increased Fireball Damage");
  });

  it("removes a second helmet enchantment from Change Enchantment 2...", async () => {
    const { dialog, onEnchant } = await openEnchantDialog({
      buttonName: "Change Enchantment 2...",
      catalog: HELMET_CATALOG,
      enchantCount: 1,
      itemId: 7,
      slotCount: 2,
    });
    await clickAndFlush(within(dialog).getByRole("button", { name: "Remove" }));
    expect(onEnchant).toHaveBeenCalledWith(7, 1, null);
  });

  it("shows non-helmet sources without Skill/All skills controls", async () => {
    const catalog: ItemEnchantmentCatalog = {
      skills: [],
      sources: [
        {
          label: "Harvest",
          lines: [
            "Quality does not increase Physical Damage/1% increased Attack Speed per 8% Quality",
          ],
          source_id: "HARVEST",
        },
      ],
    };
    const { dialog, onEnchant } = await openEnchantDialog({
      buttonName: "Change Enchantment...",
      catalog,
      enchantCount: 0,
      itemId: 3,
      slotCount: 1,
    });
    expect(screen.queryByRole("button", { name: "Change Enchantment 2..." })).toBeNull();
    expect(within(dialog).queryByLabelText("Skill:")).toBeNull();
    expect(within(dialog).queryByLabelText("All skills:")).toBeNull();
    await clickAndFlush(within(dialog).getByRole("button", { name: "Enchant" }));
    expect(onEnchant).toHaveBeenCalledWith(
      3,
      0,
      "Quality does not increase Physical Damage/1% increased Attack Speed per 8% Quality",
    );
  });
});
