// Demo implementation of PoE 1 Corrupt Item and PoE 2 Corrupted Item dialogs.
/* oxlint-disable eslint/no-magic-numbers */

import {
  ALL_CORRUPT_MODS,
  MOCK_CORRUPT_POE1,
  MOCK_CORRUPT_POE2,
  MOCK_GLIMPSE_MODS,
  MOCK_SCOURGE_DOWN,
  MOCK_SCOURGE_UP,
} from "./corrupt-data";
import type {
  BuildItemView,
  BuildView,
  CorruptItemRequest,
  CorruptModOption,
  CorruptRollRangeLine,
  CorruptSourceOptions,
  ItemAffixPreviews,
  ItemCorruptOptions,
} from "../../../types";
import {
  HELMET_PATTERN,
  LOCKED_PATTERN,
  findItem,
  isEnchantLine,
  joinImplicitSections,
  mockPreviews,
  splitImplicitSections,
} from "./shared";

function scaleMockLine(line: string, factor: number): string {
  return line.replaceAll(/\d+/gu, (match) => String(Math.round(Number(match) * factor)));
}

function buildRollRangeLine(line: string, index: number): CorruptRollRangeLine | undefined {
  const clean = line.replace(/^(?<tag>\{[^}]*\})+/u, "").trim();
  if (clean === "" || clean === "Corrupted" || !/\d/u.test(clean)) {
    return undefined;
  }
  const existing = /\{corruptedRange:(?<val>[\d.]+)\}/u.exec(line)?.groups?.["val"];
  let current = 1;
  if (existing !== undefined) {
    current = Math.min(1.22, Math.max(0.78, Number(existing)));
  }
  const labels = Array.from({ length: 45 }, (_unused, step) =>
    scaleMockLine(clean, (78 + step) / 100),
  );
  return { current, explicit_index: index, labels };
}

function mockRollRanges(raw: string): CorruptRollRangeLine[] {
  const { rest } = splitImplicitSections(raw);
  const results: CorruptRollRangeLine[] = [];
  for (const [index, line] of rest.entries()) {
    const entry = buildRollRangeLine(line, index);
    if (entry !== undefined) {
      results.push(entry);
    }
  }
  return results;
}

function poe2GlimpseSource(isGlimpse: boolean): CorruptSourceOptions {
  let slotCount = 2;
  if (isGlimpse) {
    slotCount = 8;
  }
  return {
    downside_mods: [],
    implicits_locked: false,
    mods: MOCK_GLIMPSE_MODS,
    slot_count: slotCount,
    source: "Glimpse of Chaos",
  };
}

function poe2CorruptOptions(
  item: BuildItemView,
  unique: boolean,
  rollRanges: readonly CorruptRollRangeLine[],
): ItemCorruptOptions {
  const isHelmet = HELMET_PATTERN.test(item.craft_state.base_name);
  const isGlimpse = isHelmet && item.craft_state.name === "Glimpse of Chaos";
  const sources: CorruptSourceOptions[] = [
    {
      downside_mods: [],
      implicits_locked: false,
      mods: MOCK_CORRUPT_POE2,
      slot_count: 2,
      source: "Corrupted",
    },
  ];
  let defaultSource = "Corrupted";
  if (isHelmet) {
    sources.push(poe2GlimpseSource(isGlimpse));
    if (isGlimpse) {
      defaultSource = "Glimpse of Chaos";
    }
  }
  return {
    can_roll_ranges: unique,
    default_source: defaultSource,
    roll_ranges: rollRanges,
    sources,
  };
}

function poe1BaseSources(unique: boolean, locked: boolean): CorruptSourceOptions[] {
  let scourgeSlots = 3;
  if (unique) {
    scourgeSlots = 4;
  }
  return [
    {
      downside_mods: [],
      implicits_locked: locked,
      mods: MOCK_CORRUPT_POE1,
      slot_count: 2,
      source: "Corrupted",
    },
    {
      downside_mods: MOCK_SCOURGE_DOWN,
      implicits_locked: false,
      mods: MOCK_SCOURGE_UP,
      slot_count: scourgeSlots,
      source: "Scourge",
    },
  ];
}

function poe1CorruptOptions(
  item: BuildItemView,
  unique: boolean,
  rollRanges: readonly CorruptRollRangeLine[],
): ItemCorruptOptions {
  const locked = LOCKED_PATTERN.test(item.raw);
  const sources = poe1BaseSources(unique, locked);
  if (HELMET_PATTERN.test(item.craft_state.base_name)) {
    const glimpse: CorruptSourceOptions = {
      downside_mods: [],
      implicits_locked: locked,
      mods: MOCK_GLIMPSE_MODS,
      slot_count: 2,
      source: "Glimpse of Chaos",
    };
    if (unique && item.craft_state.name.toLowerCase().includes("glimpse of chaos")) {
      sources.unshift(glimpse);
    } else {
      sources.push(glimpse);
    }
  }
  return {
    can_roll_ranges: unique,
    default_source: sources[0]?.source ?? "Corrupted",
    roll_ranges: rollRanges,
    sources,
  };
}

function mockItemCorruptOptions(build: BuildView, itemId: number): ItemCorruptOptions {
  const item = findItem(build, itemId);
  const unique = item.craft_state.rarity === "UNIQUE" || item.craft_state.rarity === "RELIC";
  let rollRanges: readonly CorruptRollRangeLine[] = [];
  if (unique) {
    rollRanges = mockRollRanges(item.raw);
  }
  if (build.game === "poe2") {
    return poe2CorruptOptions(item, unique, rollRanges);
  }
  return poe1CorruptOptions(item, unique, rollRanges);
}

function withCorruptedFlag(rest: readonly string[]): string[] {
  if (rest.some((line) => line.trim() === "Corrupted" || line.trim() === "Twice Corrupted")) {
    return [...rest];
  }
  return [...rest, "Corrupted"];
}

function rewriteRollLine(current: string, value: number): string {
  const stripped = current.replace(/\{corruptedRange:[^}]*\}/u, "");
  const rounded = Math.round(value * 100) / 100;
  if (Math.abs(rounded - 1) < 1e-6) {
    return stripped;
  }
  return `{corruptedRange:${rounded}}${stripped}`;
}

function applyRollRanges(
  rest: readonly string[],
  edits: CorruptItemRequest["roll_ranges"],
): string[] {
  const nextRest = [...rest];
  for (const edit of edits ?? []) {
    const current = nextRest[edit.explicit_index];
    if (current !== undefined) {
      nextRest[edit.explicit_index] = rewriteRollLine(current, edit.value);
    }
  }
  return withCorruptedFlag(nextRest);
}

function poe1UpdatedImplicits(
  implicits: readonly string[],
  mods: readonly CorruptModOption[],
  source: string | null | undefined,
): string[] {
  if (mods.length === 0) {
    return [...implicits];
  }
  if (source === "Scourge") {
    const kept = implicits.filter((line) => !line.includes("{scourge}"));
    return [...mods.flatMap((mod) => mod.lines.map((line) => `{scourge}${line}`)), ...kept];
  }
  const kept = implicits.filter((line) => isEnchantLine(line) || line.includes("{scourge}"));
  return [...kept, ...mods.flatMap((mod) => mod.lines)];
}

function updatedCorruptImplicits(
  game: BuildView["game"],
  implicits: readonly string[],
  request: CorruptItemRequest,
): string[] {
  const mods = (request.affix_ids ?? [])
    .map((id) => ALL_CORRUPT_MODS.find((entry) => entry.id === id))
    .filter((entry): entry is CorruptModOption => entry !== undefined);
  if (game === "poe2") {
    const kept = implicits.filter(
      (line) => !line.includes("{enchant}") || line.includes("Allocates "),
    );
    return [...mods.flatMap((mod) => mod.lines.map((line) => `{enchant}${line}`)), ...kept];
  }
  return poe1UpdatedImplicits(implicits, mods, request.source);
}

function mockCorruptItemText(
  build: BuildView,
  itemId: number,
  request: CorruptItemRequest,
): string {
  const item = findItem(build, itemId);
  const { header, implicits, rest } = splitImplicitSections(item.raw);
  if (request.mode === "roll_ranges") {
    return joinImplicitSections(header, implicits, applyRollRanges(rest, request.roll_ranges));
  }
  const nextImplicits = updatedCorruptImplicits(build.game, implicits, request);
  return joinImplicitSections(header, nextImplicits, withCorruptedFlag(rest));
}

function mockCorruptModPreviews(
  build: BuildView,
  itemId: number,
  query: { readonly affixIds: readonly string[]; readonly source: string },
): ItemAffixPreviews {
  return mockPreviews(
    build,
    itemId,
    query.affixIds.map((id) =>
      mockCorruptItemText(build, itemId, {
        affix_ids: [id],
        mode: "implicits",
        source: query.source,
      }),
    ),
  );
}

export { mockCorruptItemText, mockCorruptModPreviews, mockItemCorruptOptions };
