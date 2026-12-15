// Mock edits mirror Rust validation and Option<T> null payloads.
/* oxlint-disable eslint/max-lines, eslint/no-magic-numbers, unicorn/no-null */

// The mock implements the async IpcClient interface without waiting.
/* oxlint-disable typescript/require-await */

import {
  ALT_SLOT_HEADERS,
  INFLUENCE_NAMES,
  RANGE_TAG_PATTERN,
  isModCandidate,
  parseAnoints,
  parseMockItemControls,
  parseMockItemCraftState,
} from "../item-controls";
import type {
  BuildItemView,
  BuildView,
  Game,
  IpcClient,
  ItemCraftPatch,
  VariantSlot,
} from "../../types";
import { compatibleSlotsForItem, itemCapabilitiesOf } from "../../../header/item-slots";
import { itemNameFromRaw, itemTitleFromRaw } from "../item-pool";
import { affixSlotLines } from "./affix-matching";
import { mockSocketLimits } from "./gear-sockets";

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
  const craftState = parseMockItemCraftState(build.game, nextRaw);
  const title = itemTitleFromRaw(nextRaw);
  const all_items = build.all_items.map((item) => {
    if (item.id === itemId) {
      return {
        ...item,
        compatible_slots: compatibleSlotsForItem({
          baseName: craftState.base_name,
          game: build.game,
          isJewel: item.is_jewel,
          raw: nextRaw,
        }),
        controls,
        craft_state: craftState,
        name: itemNameFromRaw(nextRaw),
        raw: nextRaw,
        title,
      };
    }
    return item;
  });
  const items = build.items.map((item) => {
    if (item.id === itemId) {
      return { ...item, craft_state: craftState, raw: nextRaw, title };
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

interface LineRewrite {
  readonly afterPrefix: string;
  readonly nextLine: string;
  readonly prefixes: readonly string[];
}

function rewritePrefixedLine(raw: string, rewrite: LineRewrite): string {
  const lines = raw.split("\n");
  const existingIdx = lines.findIndex((line) =>
    rewrite.prefixes.some((prefix) => line.trim().startsWith(prefix)),
  );
  if (existingIdx !== -1) {
    return lines
      .map((line, idx) => {
        if (idx === existingIdx) {
          return rewrite.nextLine;
        }
        return line;
      })
      .join("\n");
  }
  lines.splice(insertIndexAfter(lines, rewrite.afterPrefix), 0, rewrite.nextLine);
  return lines.join("\n");
}

function setBaseVariant(build: BuildView, item: BuildItemView, variantId: number): BuildView {
  const base = item.controls.base_variant;
  if (base === null || !base.options.some((opt) => opt.id === variantId)) {
    throw new Error(`base variant ${variantId} is unavailable on item ${item.id}`);
  }
  const nextRaw = rewritePrefixedLine(item.raw, {
    afterPrefix: "Base Variant:",
    nextLine: `Selected Base Variant: ${variantId}`,
    prefixes: ["Selected Base Variant:"],
  });
  return updateRawById(build, item.id, nextRaw);
}

function setVersion(build: BuildView, item: BuildItemView, versionId: number): BuildView {
  if (!(item.controls.version?.options ?? []).some((opt) => opt.id === versionId)) {
    throw new Error(`version ${versionId} is unavailable on item ${item.id}`);
  }
  const nextRaw = rewritePrefixedLine(item.raw, {
    afterPrefix: "Version:",
    nextLine: `Selected Version: ${versionId}`,
    prefixes: ["Selected Version:"],
  });
  return updateRawById(build, item.id, nextRaw);
}

function setAltVariant(
  build: BuildView,
  item: BuildItemView,
  input: { readonly altSlot: number; readonly variantId: number },
): BuildView {
  const alt = item.controls.alt_variants.find((entry) => entry.slot === input.altSlot);
  if (alt === undefined || !alt.options.some((opt) => opt.id === input.variantId)) {
    throw new Error(`alt variant ${input.variantId} is unavailable for slot ${input.altSlot}`);
  }
  const header = ALT_SLOT_HEADERS.find(([num]) => num === input.altSlot);
  const prefixes = header?.[2] ?? ["Selected Alt Variant:"];
  const label = prefixes[0] ?? "Selected Alt Variant:";
  const nextRaw = rewritePrefixedLine(item.raw, {
    afterPrefix: "Variant:",
    nextLine: `${label} ${input.variantId}`,
    prefixes,
  });
  return updateRawById(build, item.id, nextRaw);
}

function setMockItemVariantSlot(
  build: BuildView,
  input: { readonly itemId: number; readonly slot: VariantSlot; readonly variantId: number },
): BuildView {
  if (input.slot === "primary") {
    return setMockItemVariant(build, input.itemId, input.variantId);
  }
  const item = findItemOrThrow(build, input.itemId);
  if (input.slot === "base") {
    return setBaseVariant(build, item, input.variantId);
  }
  if (input.slot === "version") {
    return setVersion(build, item, input.variantId);
  }
  return setAltVariant(build, item, { altSlot: input.slot.alt, variantId: input.variantId });
}

function formatTaggedMod(tag: string, text: string): string {
  const lower = tag.trim().toLowerCase();
  if (lower === "explicit") {
    return text.trim();
  }
  return `{${lower}}${text.trim()}`;
}

function formatHeaderLines(state: BuildItemView["craft_state"]): string[] {
  const lines = [`Rarity: ${state.rarity}`];
  const named = state.rarity === "RARE" || state.rarity === "UNIQUE" || state.rarity === "RELIC";
  if (named) {
    lines.push(state.name || "Crafted Item", state.base_name);
  } else {
    lines.push(state.base_name || state.name);
  }
  if (state.quality !== null) {
    lines.push(`Quality: +${state.quality}%`);
  }
  if (state.sockets !== "") {
    lines.push(`Sockets: ${state.sockets}`);
  }
  return lines;
}

function formatPropertyLines(state: BuildItemView["craft_state"]): string[] {
  const lines = [
    ...state.influences.map((influence) => `${influence} Item`),
    ...affixSlotLines(state.affix_slots),
  ];
  if (state.synthesised) {
    lines.push("Synthesised Item");
  }
  if (state.catalyst !== null) {
    lines.push(`Catalyst: ${state.catalyst}`);
    if (state.catalyst_quality !== null) {
      lines.push(`CatalystQuality: ${state.catalyst_quality}`);
    }
  }
  return lines;
}

function formatModAndFlagLines(state: BuildItemView["craft_state"]): string[] {
  const implicits = state.mods.filter((mod) => mod.tag === "implicit" || mod.tag === "enchant");
  const explicits = state.mods.filter((mod) => mod.tag !== "implicit" && mod.tag !== "enchant");
  const lines = [
    `Implicits: ${implicits.length}`,
    ...[...implicits, ...explicits].map((mod) => formatTaggedMod(mod.tag, mod.text)),
  ];
  if (state.twice_corrupted) {
    lines.push("Twice Corrupted");
  } else if (state.corrupted) {
    lines.push("Corrupted");
  }
  if (state.mirrored) {
    lines.push("Mirrored");
  }
  return lines;
}

function buildCraftedRaw(state: BuildItemView["craft_state"]): string {
  return [
    ...formatHeaderLines(state),
    ...formatPropertyLines(state),
    ...formatModAndFlagLines(state),
  ].join("\n");
}

function anointTag(game: Game): string {
  if (game === "poe1") {
    return "crafted";
  }
  return "enchant";
}

function applyAnointPatch(
  game: Game,
  mods: BuildItemView["craft_state"]["mods"],
  patch: ItemCraftPatch["anoint"],
): BuildItemView["craft_state"]["mods"] {
  if (patch === undefined) {
    return mods;
  }
  const anoints = mods.filter((mod) => /^Allocates\s+/iu.test(mod.text));
  const others = mods.filter((mod) => !anoints.includes(mod));
  const next = anoints.filter((_mod, index) => index !== patch.slot);
  if (patch.notable !== null) {
    const text = `Allocates ${patch.notable.trim()}`;
    next.splice(patch.slot, 0, { tag: anointTag(game), text });
  }
  return [...next, ...others];
}

function nextCraftMods(
  game: Game,
  mods: BuildItemView["craft_state"]["mods"],
  patch: ItemCraftPatch,
): BuildItemView["craft_state"]["mods"] {
  let next = [...mods];
  if (patch.remove_mod_index !== undefined) {
    if (patch.remove_mod_index < 0 || patch.remove_mod_index >= next.length) {
      throw new Error(`modifier index ${patch.remove_mod_index} is out of range`);
    }
    next.splice(patch.remove_mod_index, 1);
  }
  next = [...applyAnointPatch(game, next, patch.anoint)];
  if (patch.add_mod !== undefined && patch.add_mod.text.trim() !== "") {
    next.push({ tag: patch.add_mod.tag, text: patch.add_mod.text.trim() });
  }
  return next;
}

function validateMockCraftPatch(game: Game, patch: ItemCraftPatch): void {
  if (game === "poe1" && patch.twice_corrupted !== undefined) {
    throw new Error("twice corrupted requires PoE 2");
  }
  if (game === "poe2" && patch.influences !== undefined) {
    throw new Error("influences require PoE 1");
  }
  if (patch.influences !== undefined && patch.influences.length > 2) {
    throw new Error("select at most two influences");
  }
  if (patch.influences !== undefined) {
    for (const inf of patch.influences) {
      if (!INFLUENCE_NAMES.includes(inf)) {
        throw new Error(`unknown influence '${inf}'`);
      }
    }
  }
}

function resolveNullableField(
  patchValue: string | null | undefined,
  prevValue: string | null,
): string | null {
  if (patchValue === undefined) {
    return prevValue;
  }
  return patchValue;
}

function resolveTwiceCorrupted(prev: boolean, patch: ItemCraftPatch): boolean {
  if (patch.corrupted === false) {
    return false;
  }
  return patch.twice_corrupted ?? prev;
}

function resolveCatalystQuality(
  catalyst: string | null,
  prevQuality: number | null,
  patchQuality: number | undefined,
): number | null {
  if (catalyst === null) {
    return null;
  }
  return patchQuality ?? prevQuality ?? 20;
}

function resolveCraftCaps(
  game: Game,
  existing: BuildItemView,
  patch: ItemCraftPatch,
): ReturnType<typeof itemCapabilitiesOf> {
  const caps = itemCapabilitiesOf({
    baseName: existing.craft_state.base_name,
    game,
    raw: existing.raw,
    sockets: patch.sockets ?? existing.craft_state.sockets,
  });
  if (patch.anoint?.notable !== undefined && patch.anoint.slot >= caps.anoint_slots) {
    throw new Error("this item cannot be anointed");
  }
  return caps;
}

/** A crafting update, with the rarity and the name that an affix craft gives a normal item. */
interface MockCraftPatch extends ItemCraftPatch {
  readonly rarity?: string;
  readonly name?: string;
}

function updateMockItemCraft(build: BuildView, itemId: number, patch: MockCraftPatch): BuildView {
  validateMockCraftPatch(build.game, patch);
  const existing = findItemOrThrow(build, itemId);
  const prev = existing.craft_state;
  const nextCaps = resolveCraftCaps(build.game, existing, patch);
  const twiceCorrupted = resolveTwiceCorrupted(prev.twice_corrupted, patch);
  const catalyst = resolveNullableField(patch.catalyst, prev.catalyst);
  const mods = nextCraftMods(build.game, prev.mods, patch);
  const nextState: BuildItemView["craft_state"] = {
    ...nextCaps,
    affix_slots: prev.affix_slots,
    anoints: parseAnoints(mods),
    base_lines: prev.base_lines,
    base_name: prev.base_name,
    catalyst,
    catalyst_quality: resolveCatalystQuality(
      catalyst,
      prev.catalyst_quality,
      patch.catalyst_quality,
    ),
    cluster: prev.cluster,
    cluster_notable_positions: prev.cluster_notable_positions,
    corrupted: twiceCorrupted || (patch.corrupted ?? prev.corrupted),
    foulborn: prev.foulborn,
    influences: patch.influences ?? prev.influences,
    mirrored: patch.mirrored ?? prev.mirrored,
    mods,
    name: patch.name ?? prev.name,
    quality: patch.quality ?? prev.quality,
    rarity: (patch.rarity ?? prev.rarity).toUpperCase(),
    socket_limits: mockSocketLimits(build.game, patch.sockets ?? prev.sockets),
    sockets: patch.sockets ?? prev.sockets,
    synthesised: prev.synthesised,
    twice_corrupted: twiceCorrupted,
  };
  return updateRawById(build, itemId, buildCraftedRaw(nextState));
}

type ItemControlMockCommands = Pick<
  IpcClient,
  "setItemModRange" | "setItemRune" | "setItemVariant" | "setItemVariantSlot" | "updateItemCraft"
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
    setItemVariantSlot: async (itemId, slot, variantId) =>
      edit((build) => setMockItemVariantSlot(build, { itemId, slot, variantId })),
    updateItemCraft: async (itemId, patch) =>
      edit((build) => updateMockItemCraft(build, itemId, patch)),
  };
}

export {
  buildCraftedRaw,
  createItemControlMockCommands,
  findItemOrThrow,
  updateMockItemCraft,
  updateRawById,
};
