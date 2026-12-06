// Item slot and tree jewel socket diff of two mock builds.
/* oxlint-disable unicorn/no-null */

// The rarity, name, and base lines have fixed positions in item text; short ternaries keep
// Helpers flat.
/* oxlint-disable eslint/no-magic-numbers, eslint/no-ternary */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, DiffKind, ItemDiffSummary, ItemSlotDiff } from "../../types";

/** The kind of an entry in the base, the target, or both. `undefined` when in neither. */
function kindOf(inBase: boolean, inTarget: boolean): DiffKind | undefined {
  if (inBase && inTarget) {
    return "changed";
  }
  if (inBase) {
    return "removed";
  }
  return inTarget ? "added" : undefined;
}

/** The keys of both sides, sorted. */
function sortedUnion(base: Iterable<string>, target: Iterable<string>): readonly string[] {
  return [...new Set([...base, ...target])].toSorted((left, right) => left.localeCompare(right));
}

/** An item in a slot, with its text for the change check. */
interface SlotItem {
  readonly id: number;
  readonly title: string;
  readonly raw: string;
  /** `null` for a tree jewel socket. */
  readonly active: boolean | null;
}

function slotItems(build: BuildView): ReadonlyMap<string, SlotItem> {
  const slots = new Map<string, SlotItem>();
  for (const item of build.items) {
    slots.set(item.slot, item);
  }
  for (const socket of build.jewel_sockets) {
    const jewel = build.jewel_items.find((entry) => entry.id === socket.item_id);
    if (jewel !== undefined) {
      slots.set(`Jewel Socket ${socket.node_id}`, { ...jewel, active: null });
    }
  }
  return slots;
}

function itemSummary(
  item: SlotItem | undefined,
  other: SlotItem | undefined,
): ItemDiffSummary | null {
  if (item === undefined) {
    return null;
  }
  const lines = item.raw.split("\n").map((line) => line.trim());
  const rarity = lines[0]?.replace(/^Rarity: /u, "") ?? null;
  return {
    base_name: lines[2] ?? null,
    item_id: item.id,
    name: item.title,
    rarity,
    raw_text_changed: other !== undefined && other.raw !== item.raw,
  };
}

function diffItems(base: BuildView, target: BuildView): readonly ItemSlotDiff[] {
  const baseSlots = slotItems(base);
  const targetSlots = slotItems(target);
  return sortedUnion(baseSlots.keys(), targetSlots.keys()).flatMap((slot) => {
    const from = baseSlots.get(slot);
    const to = targetSlots.get(slot);
    const kind = kindOf(from !== undefined, to !== undefined);
    if (kind === undefined || (from?.raw === to?.raw && from?.active === to?.active)) {
      return [];
    }
    return [
      {
        base_active: from?.active ?? null,
        base_summary: itemSummary(from, to),
        kind,
        slot,
        target_active: to?.active ?? null,
        target_summary: itemSummary(to, from),
      },
    ];
  });
}

export { diffItems, kindOf, sortedUnion };
