// Item slot and tree jewel socket diff of two mock builds.
/* oxlint-disable unicorn/no-null */

// The rarity, name, and base lines have fixed positions in item text; short ternaries keep
// Helpers flat.
/* oxlint-disable eslint/no-magic-numbers, eslint/no-ternary */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, DiffKind, ItemDiffSummary, ItemSlotDiff } from "../../types";

const NAMED_RARITIES: ReadonlySet<string> = new Set(["RARE", "RELIC", "UNIQUE"]);
const ITEM_SEPARATOR = "--------";
const HEADER_KEY_RE = /^[A-Za-z0-9 ()]+$/u;

/** Codepoint order matching Rust `BTreeSet` / `sort_unstable`. */
function compareCodepoints(left: string, right: string): number {
  if (left < right) {
    return -1;
  }
  return left > right ? 1 : 0;
}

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

/** The keys of both sides, sorted in codepoint lexicographic order. */
function sortedUnion(base: Iterable<string>, target: Iterable<string>): readonly string[] {
  return [...new Set([...base, ...target])].toSorted(compareCodepoints);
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

function isItemHeaderOrSeparator(line: string): boolean {
  if (line === ITEM_SEPARATOR || line.startsWith("{")) {
    return true;
  }
  const colon = line.indexOf(":");
  return colon > 0 && HEADER_KEY_RE.test(line.slice(0, colon));
}

function parseHeaderLines(lines: readonly string[]): {
  readonly rarity: string | null;
  readonly bodyStart: number;
} {
  let index = 0;
  let rarity: string | null = null;
  const firstLine = lines[index];
  if (firstLine?.startsWith("Rarity:") === true) {
    rarity = firstLine.slice("Rarity:".length).trim().toUpperCase();
    index += 1;
  }
  while (lines[index] === ITEM_SEPARATOR) {
    index += 1;
  }
  return { bodyStart: index, rarity };
}

function resolveBaseName(candidate: string | undefined, name: string | null): string | null {
  return candidate !== undefined && !isItemHeaderOrSeparator(candidate) ? candidate : name;
}

function itemIdentity(raw: string): {
  readonly rarity: string | null;
  readonly name: string | null;
  readonly baseName: string | null;
} {
  const rawLines = raw.split(/\r?\n/u).map((line) => line.trim());
  const unidentified = rawLines.includes("Unidentified");
  const lines = rawLines.filter((line) => line !== "" && !line.startsWith("Item Class:"));
  const { bodyStart, rarity } = parseHeaderLines(lines);
  const name = lines[bodyStart] ?? null;
  const hasBaseLine = !unidentified && rarity !== null && NAMED_RARITIES.has(rarity);
  return {
    baseName: resolveBaseName(hasBaseLine ? lines[bodyStart + 1] : undefined, name),
    name,
    rarity,
  };
}

function itemSummary(
  item: SlotItem | undefined,
  other: SlotItem | undefined,
): ItemDiffSummary | null {
  if (item === undefined) {
    return null;
  }
  const { rarity, name, baseName } = itemIdentity(item.raw);
  return {
    base_name: baseName,
    item_id: item.id,
    name,
    rarity,
    raw_text_changed: item.raw !== other?.raw,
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
