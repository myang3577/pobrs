// Demo implementation of PoE 1 Enchant Item dialog queries and edits.
/* oxlint-disable eslint/no-magic-numbers */

import type { BuildView, ItemAffixPreviews, ItemEnchantmentCatalog } from "../../../types";
import {
  HELMET_PATTERN,
  findItem,
  isEnchantLine,
  joinImplicitSections,
  mockPreviews,
  splitImplicitSections,
} from "./shared";

function mockItemEnchantments(build: BuildView, itemId: number): ItemEnchantmentCatalog {
  const item = findItem(build, itemId);
  if (build.game !== "poe1") {
    return { skills: [], sources: [] };
  }
  if (HELMET_PATTERN.test(item.craft_state.base_name)) {
    const used = new Set(build.skills.flatMap((group) => group.gems.map((gem) => gem.name_spec)));
    return {
      skills: [
        {
          skill: "Arc",
          sources: [
            {
              label: "Eternal Labyrinth",
              lines: ["15% increased Arc Damage"],
              source_id: "ENDGAME",
            },
          ],
          used_in_build: used.has("Arc"),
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
          used_in_build: used.has("Fireball") || used.size === 0,
        },
      ],
      sources: [],
    };
  }
  return {
    skills: [],
    sources: [
      {
        label: "Eternal Labyrinth",
        lines: [
          "16% increased Attack and Cast Speed if you've Killed Recently",
          "+8% chance to Suppress Spell Damage if you've/taken Spell Damage Recently",
        ],
        source_id: "ENDGAME",
      },
      {
        label: "Harvest",
        lines: [
          "Quality does not increase Physical Damage/1% increased Attack Speed per 8% Quality",
        ],
        source_id: "HARVEST",
      },
    ],
  };
}

function removeEnchantAt(
  enchants: readonly string[],
  enchantSlots: number,
  slot: number,
): string[] {
  if (enchantSlots < 2) {
    return [];
  }
  const next = [...enchants];
  next.splice(slot, 1);
  return next;
}

function updatedEnchantLines(
  enchants: readonly string[],
  enchantSlots: number,
  edit: { readonly line: string | null; readonly slot: number },
): string[] {
  if (edit.line === null) {
    return removeEnchantAt(enchants, enchantSlots, edit.slot);
  }
  if (edit.line.includes("/")) {
    return edit.line.split("/").map((part) => `{crafted}${part}`);
  }
  const next = [...enchants];
  if (edit.slot < next.length) {
    next[edit.slot] = `{crafted}${edit.line}`;
    return next;
  }
  return [...next, `{crafted}${edit.line}`];
}

function mockEnchantItemText(
  build: BuildView,
  itemId: number,
  edit: { readonly line: string | null; readonly slot: number },
): string {
  const item = findItem(build, itemId);
  const { header, implicits, rest } = splitImplicitSections(item.raw);
  const enchants = implicits.filter((entry) => isEnchantLine(entry));
  const others = implicits.filter((entry) => !isEnchantLine(entry));
  const nextEnchants = updatedEnchantLines(enchants, item.craft_state.enchant_slots, edit);
  return joinImplicitSections(header, [...nextEnchants, ...others], rest);
}

function mockEnchantPreviews(
  build: BuildView,
  itemId: number,
  query: { readonly lines: readonly string[]; readonly slot: number },
): ItemAffixPreviews {
  return mockPreviews(
    build,
    itemId,
    query.lines.map((line) => mockEnchantItemText(build, itemId, { line, slot: query.slot })),
  );
}

export { mockEnchantItemText, mockEnchantPreviews, mockItemEnchantments };
