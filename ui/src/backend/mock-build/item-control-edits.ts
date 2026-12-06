// Mock edits mirror Rust validation and Option<T> null payloads.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// The mock implements the async IpcClient interface without waiting.
/* oxlint-disable typescript/require-await */

import type { BuildItemView, BuildView, IpcClient } from "../types";
import { RANGE_TAG_PATTERN, isModCandidate, parseMockItemControls } from "./item-controls";

function findItemOrThrow(build: BuildView, itemId: number): BuildItemView {
  const item = build.all_items.find((entry) => entry.id === itemId);
  if (item === undefined) {
    throw new Error(`item ${itemId} not found in the active build`);
  }
  return item;
}

function updateRawById(build: BuildView, itemId: number, nextRaw: string): BuildView {
  findItemOrThrow(build, itemId);
  const controls = parseMockItemControls(build.game, nextRaw);
  const all_items = build.all_items.map((item) => {
    if (item.id === itemId) {
      return { ...item, controls, raw: nextRaw };
    }
    return item;
  });
  const items = build.items.map((item) => {
    if (item.id === itemId) {
      return { ...item, raw: nextRaw };
    }
    return item;
  });
  return { ...build, all_items, items };
}

function insertIndexAfter(lines: readonly string[], prefix: string): number {
  const found = lines.findLastIndex((line) => line.trim().startsWith(prefix));
  if (found !== -1) {
    return found + 1;
  }
  return lines.length;
}

function rewriteMockRuneLines(raw: string, runes: readonly (string | null)[]): string {
  const replacement = runes.map((name) => `Rune: ${name ?? "None"}`);
  const lines = raw.split("\n");
  const firstRune = lines.findIndex((line) => line.trim().startsWith("Rune:"));
  if (firstRune !== -1) {
    const withoutRunes = lines.filter((line) => !line.trim().startsWith("Rune:"));
    withoutRunes.splice(firstRune, 0, ...replacement);
    return withoutRunes.join("\n");
  }
  lines.splice(insertIndexAfter(lines, "Sockets:"), 0, ...replacement);
  return lines.join("\n");
}

function normalizeRuneName(runeName: string | null): string | null {
  if (runeName === null) {
    return null;
  }
  const trimmed = runeName.trim();
  if (trimmed === "" || trimmed === "None") {
    return null;
  }
  return trimmed;
}

function setMockItemRune(
  build: BuildView,
  input: {
    readonly itemId: number;
    readonly runeName: string | null;
    readonly socketIndex: number;
  },
): BuildView {
  if (build.game !== "poe2") {
    throw new Error("runes are only supported for PoE 2");
  }
  const item = findItemOrThrow(build, input.itemId);
  if (input.socketIndex < 0 || input.socketIndex >= item.controls.rune_sockets) {
    throw new Error(`rune socket ${input.socketIndex} is out of range`);
  }
  const normalized = normalizeRuneName(input.runeName);
  if (normalized !== null && !item.controls.compatible_runes.includes(normalized)) {
    throw new Error(`rune '${normalized}' is not compatible with this item`);
  }
  const nextRunes = item.controls.runes.map((entry, idx) => {
    if (idx === input.socketIndex) {
      return normalized;
    }
    return entry;
  });
  return updateRawById(build, input.itemId, rewriteMockRuneLines(item.raw, nextRunes));
}

function rewriteSelectedVariant(raw: string, variant: number): string {
  const lines = raw.split("\n");
  const existingIdx = lines.findIndex((line) => line.trim().startsWith("Selected Variant:"));
  if (existingIdx !== -1) {
    return lines
      .map((line) => {
        if (line.trim().startsWith("Selected Variant:")) {
          return `Selected Variant: ${variant}`;
        }
        return line;
      })
      .join("\n");
  }
  lines.splice(insertIndexAfter(lines, "Variant:"), 0, `Selected Variant: ${variant}`);
  return lines.join("\n");
}

function setMockItemVariant(build: BuildView, itemId: number, variant: number): BuildView {
  const item = findItemOrThrow(build, itemId);
  if (item.controls.uses_variant_groups) {
    throw new Error("grouped or versioned item variants cannot be edited as a primary variant");
  }
  if (!item.controls.variant_options.some((opt) => opt.id === variant)) {
    throw new Error(`variant ${variant} is not valid for item ${itemId}`);
  }
  return updateRawById(build, itemId, rewriteSelectedVariant(item.raw, variant));
}

function replaceRangeTag(line: string, tag: string): string {
  if (RANGE_TAG_PATTERN.test(line)) {
    return line.replace(RANGE_TAG_PATTERN, tag);
  }
  return `${tag}${line}`;
}

function rewriteModLineRange(raw: string, lineId: number, tag: string): string {
  const lines = raw.split("\n");
  const startIdx = lines.findIndex((line) => {
    const trimmed = line.trim();
    return trimmed.startsWith("Implicits:") || trimmed === "--------";
  });
  if (startIdx === -1) {
    return raw;
  }
  let modId = 0;
  return lines
    .map((line, idx) => {
      if (idx <= startIdx || !isModCandidate(line.trim())) {
        return line;
      }
      modId += 1;
      if (modId === lineId) {
        return replaceRangeTag(line, tag);
      }
      return line;
    })
    .join("\n");
}

function setMockItemModRange(
  build: BuildView,
  input: { readonly itemId: number; readonly lineId: number; readonly value: number },
): BuildView {
  if (!Number.isFinite(input.value) || input.value < 0 || input.value > 1) {
    throw new Error(`mod range ${input.value} must be a finite number between 0.0 and 1.0`);
  }
  const item = findItemOrThrow(build, input.itemId);
  if (!item.controls.rollable_mods.some((mod) => mod.line_id === input.lineId)) {
    throw new Error(`mod line ${input.lineId} is not an active rollable modifier`);
  }
  const tag = `{range:${Number(input.value.toFixed(4)).toString()}}`;
  return updateRawById(build, input.itemId, rewriteModLineRange(item.raw, input.lineId, tag));
}

type ItemControlMockCommands = Pick<
  IpcClient,
  "setItemModRange" | "setItemRune" | "setItemVariant"
>;

function createItemControlMockCommands(
  edit: (fn: (build: BuildView) => BuildView) => BuildView,
): ItemControlMockCommands {
  return {
    setItemModRange: async (itemId, lineId, value) =>
      edit((build) => setMockItemModRange(build, { itemId, lineId, value })),
    setItemRune: async (itemId, socketIndex, runeName) =>
      edit((build) => setMockItemRune(build, { itemId, runeName, socketIndex })),
    setItemVariant: async (itemId, variant) =>
      edit((build) => setMockItemVariant(build, itemId, variant)),
  };
}

export { createItemControlMockCommands };
