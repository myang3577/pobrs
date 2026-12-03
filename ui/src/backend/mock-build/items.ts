// The demo edits mirror the Rust commands, including their error text.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, TreeGraphView } from "../types";
import { isToggleableConsumableSlot } from "../../header/game-metadata";
import { socketedJewelTexts } from "./jewels";

function upsertBy<TEntry>(
  list: readonly TEntry[],
  matches: (entry: TEntry) => boolean,
  nextEntry: TEntry,
): readonly TEntry[] {
  if (list.some((entry) => matches(entry))) {
    return list.map((entry) => {
      if (matches(entry)) {
        return nextEntry;
      }
      return entry;
    });
  }
  return [...list, nextEntry];
}

function itemTitleFromRaw(raw: string): string {
  const lines: string[] = [];
  for (const rawLine of raw.split("\n")) {
    const line = rawLine.trim();
    if (line === "--------") {
      break;
    }
    if (line !== "" && !line.startsWith("Item Class:") && !line.startsWith("Rarity:")) {
      lines.push(line);
      if (lines.length === 2) {
        break;
      }
    }
  }
  return lines.join(" — ") || "Custom Item";
}

function buildItemEntry(slot: string, rawText: string, active = true): BuildView["items"][number] {
  const trimmedSlot = slot.trim();
  const trimmedText = rawText.trim();
  if (trimmedSlot === "" || trimmedText === "") {
    throw new Error("item slot or text is empty");
  }
  return {
    active,
    raw: trimmedText,
    slot: trimmedSlot,
    title: itemTitleFromRaw(trimmedText),
  };
}

function equipCustomItem(build: BuildView, slot: string, rawText: string): BuildView {
  const nextItem = buildItemEntry(slot, rawText);
  return {
    ...build,
    items: upsertBy(build.items, (item) => item.slot === nextItem.slot, nextItem),
  };
}

function updateItemText(build: BuildView, slot: string, rawText: string): BuildView {
  const trimmedSlot = slot.trim();
  const existing = build.items.find((item) => item.slot === trimmedSlot);
  const nextItem = buildItemEntry(slot, rawText, existing?.active ?? true);
  if (existing === undefined) {
    throw new Error(`equipped item in slot ${nextItem.slot} not found in the active build`);
  }
  return {
    ...build,
    items: upsertBy(build.items, (item) => item.slot === nextItem.slot, nextItem),
  };
}

function unequipSlot(build: BuildView, slot: string): BuildView {
  const trimmedSlot = slot.trim();
  if (!build.items.some((item) => item.slot === trimmedSlot)) {
    throw new Error(`item slot ${trimmedSlot} not found in the active build`);
  }
  return { ...build, items: build.items.filter((item) => item.slot !== trimmedSlot) };
}

function toggleFlask(build: BuildView, slot: string): BuildView {
  const trimmedSlot = slot.trim();
  if (trimmedSlot === "") {
    throw new Error("item slot is empty");
  }
  if (!isToggleableConsumableSlot(build.game, trimmedSlot)) {
    throw new Error(`slot '${trimmedSlot}' is not a flask slot`);
  }
  if (!build.items.some((item) => item.slot === trimmedSlot)) {
    throw new Error(`equipped flask in slot ${trimmedSlot} not found in the active build`);
  }
  return {
    ...build,
    items: build.items.map((item) => {
      if (item.slot === trimmedSlot) {
        return { ...item, active: !item.active };
      }
      return item;
    }),
  };
}

function masteryModLines(build: BuildView, tree?: TreeGraphView): string[] {
  if (tree === undefined) {
    return [];
  }
  const allocated = new Set(build.allocated_nodes);
  const byId = new Map(tree.nodes.map((node) => [node.id, node]));
  return Object.entries(build.mastery_effects).flatMap(([nodeIdText, effectId]) => {
    const nodeId = Number(nodeIdText);
    if (!allocated.has(nodeId)) {
      return [];
    }
    const effect = byId.get(nodeId)?.mastery_effects.find((entry) => entry.id === effectId);
    return effect?.stats ?? [];
  });
}

/** Modifier lines of the active equipped items, active mastery effects, and `customMods`. */
function modLines(build: BuildView, tree?: TreeGraphView): string[] {
  const custom = build.config.find((input) => input.name === "customMods")?.value ?? "";
  const masteryLines = masteryModLines(build, tree);
  const activeItemRaw = build.items
    .filter((item) => !isToggleableConsumableSlot(build.game, item.slot) || item.active)
    .map((item) => item.raw);
  return [...activeItemRaw, ...socketedJewelTexts(build), custom, ...masteryLines].flatMap((text) =>
    text.split("\n"),
  );
}

function sumModStat(build: BuildView, pattern: RegExp, tree?: TreeGraphView): number {
  let total = 0;
  for (const line of modLines(build, tree)) {
    const amount = pattern.exec(line.trim())?.groups?.["amount"];
    if (amount !== undefined) {
      total += Number(amount);
    }
  }
  return total;
}

interface ExtraModBonuses {
  readonly armour: number;
  readonly coldResist: number;
  readonly evasion: number;
  readonly fireResist: number;
  readonly life: number;
  readonly lightningResist: number;
  readonly str: number;
}

function extraModBonuses(build: BuildView, tree?: TreeGraphView): ExtraModBonuses {
  return {
    armour: sumModStat(build, /^\+(?<amount>\d+)\s+to Armour/u, tree),
    coldResist: sumModStat(build, /^\+(?<amount>\d+)%\s+to Cold Resistance/u, tree),
    evasion: sumModStat(build, /^\+(?<amount>\d+)\s+to Evasion Rating/u, tree),
    fireResist: sumModStat(build, /^\+(?<amount>\d+)%\s+to Fire Resistance/u, tree),
    life: sumModStat(build, /^\+(?<amount>\d+)\s+to maximum Life/u, tree),
    lightningResist: sumModStat(build, /^\+(?<amount>\d+)%\s+to Lightning Resistance/u, tree),
    str: sumModStat(build, /^\+(?<amount>\d+)\s+to Strength/u, tree),
  };
}

export { equipCustomItem, extraModBonuses, toggleFlask, unequipSlot, updateItemText, upsertBy };
