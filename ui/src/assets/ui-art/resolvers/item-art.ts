// Item art key mappings mirror upstream PoB 1 / PoE 2 Tooltip.lua and ItemsTab.lua rules.

import type { AssetManifestContextValue } from "./asset-context-state";
import type { GameAssetManifest } from "../../../backend/types";
import { resolveUiIconUrl } from "./asset-context-state";

const POE1_DOUBLE_LINE_HEIGHT = 54;
const POE2_DOUBLE_LINE_HEIGHT = 58;
const SINGLE_LINE_HEIGHT = 38;
const EMPTY_COUNT = 0;
const MAX_FLANKING_BADGES = 2;

/** Three-slice header key tuple referencing `manifest.ui_icons` entries. */
interface ThreeSliceKeys {
  readonly left: string;
  readonly middle: string;
  readonly right: string;
  /** Optional minimum height in CSS pixels matching the slice art. */
  readonly height?: number | undefined;
}

/** Visual rarity tier used to resolve 3-slice item headers and separators. */
type ItemArtRarity = "FOIL" | "GEM" | "MAGIC" | "NORMAL" | "RARE" | "UNIQUE";

interface ItemHeaderArtInput {
  readonly rarity: ItemArtRarity;
  readonly isRunic?: boolean | undefined;
}

interface ItemHeaderArt {
  readonly headerKeys: ThreeSliceKeys;
  readonly separatorKey: string;
}

const RARITY_TO_TOKEN: Readonly<Record<ItemArtRarity, string>> = {
  FOIL: "foil",
  GEM: "gem",
  MAGIC: "magic",
  NORMAL: "white",
  RARE: "rare",
  UNIQUE: "unique",
};

const DOUBLE_LINE_RARITIES = new Set<ItemArtRarity>(["FOIL", "RARE", "UNIQUE"]);

function headerHeightFor(manifest: GameAssetManifest | undefined, rarity: ItemArtRarity): number {
  if (!DOUBLE_LINE_RARITIES.has(rarity)) {
    return SINGLE_LINE_HEIGHT;
  }
  if (manifest?.game === "poe2") {
    return POE2_DOUBLE_LINE_HEIGHT;
  }
  return POE1_DOUBLE_LINE_HEIGHT;
}

function headerPrefixFor(
  manifest: GameAssetManifest | undefined,
  token: string,
  input: ItemHeaderArtInput,
): string {
  const runicPrefix = `runicitemsheader${token}`;
  const useRunic =
    input.isRunic === true &&
    input.rarity !== "GEM" &&
    manifest?.ui_icons[`${runicPrefix}left`] !== undefined &&
    manifest.ui_icons[`${runicPrefix}middle`] !== undefined &&
    manifest.ui_icons[`${runicPrefix}right`] !== undefined;
  if (useRunic) {
    return runicPrefix;
  }
  return `itemsheader${token}`;
}

/**
 * Resolves the 3-slice header and separator keys for an item rarity.
 *
 * Uses `runicitemsheader*` in `PoE` 2 when `isRunic` is set and all three slice keys exist.
 */
function resolveItemHeaderArt(
  manifest: GameAssetManifest | undefined,
  input: ItemHeaderArtInput,
): ItemHeaderArt {
  const token = RARITY_TO_TOKEN[input.rarity];
  const prefix = headerPrefixFor(manifest, token, input);
  return {
    headerKeys: {
      height: headerHeightFor(manifest, input.rarity),
      left: `${prefix}left`,
      middle: `${prefix}middle`,
      right: `${prefix}right`,
    },
    separatorKey: `itemsseparator${token}`,
  };
}

/** Returns true only when all three slice keys resolve to valid URLs in the manifest. */
function hasAllHeaderSlices(assets: AssetManifestContextValue, keys: ThreeSliceKeys): boolean {
  return (
    resolveUiIconUrl(assets, keys.left) !== undefined &&
    resolveUiIconUrl(assets, keys.middle) !== undefined &&
    resolveUiIconUrl(assets, keys.right) !== undefined
  );
}

interface PriorityRule {
  readonly aliases: readonly string[];
  readonly iconKey: string;
}

/** Upstream PoB 1 `SetTooltipHeaderInfluence` priority order (after Exarch + Eater pair). */
const POE1_PRIMARY_RULES: readonly PriorityRule[] = [
  { aliases: ["fractured"], iconKey: "fracturedicon" },
  { aliases: ["experimented"], iconKey: "experimentedicon" },
  { aliases: ["foulborn", "mutated", "breach"], iconKey: "breachicon" },
  { aliases: ["veiled"], iconKey: "veiledicon" },
  { aliases: ["exarch", "searing exarch"], iconKey: "exarchicon" },
  { aliases: ["eater", "eater of worlds"], iconKey: "eatericon" },
  { aliases: ["shaper"], iconKey: "shapericon" },
  { aliases: ["elder"], iconKey: "eldericon" },
  { aliases: ["crusader"], iconKey: "crusadericon" },
  { aliases: ["redeemer"], iconKey: "redeemericon" },
  { aliases: ["hunter"], iconKey: "huntericon" },
  { aliases: ["warlord"], iconKey: "warlordicon" },
  { aliases: ["vestigial"], iconKey: "vestigialicon" },
];

/** Fallback PoE 1 badges shown only when no primary influence occupies a header slot. */
const POE1_FALLBACK_RULES: readonly PriorityRule[] = [
  { aliases: ["synthesis", "synthesised"], iconKey: "synthesisicon" },
  { aliases: ["memory"], iconKey: "memoryicon" },
];

/** Upstream PoB 2 `SetTooltipHeaderInfluence` rules: only Desecrated and Mutated show badges. */
const POE2_BADGE_RULES: readonly PriorityRule[] = [
  { aliases: ["desecrated"], iconKey: "veileditemsymbol" },
  { aliases: ["mutated"], iconKey: "vaalitemicon" },
];

function normalizeMarkers(markers: readonly string[]): readonly string[] {
  return markers.map((marker) => marker.trim().toLowerCase());
}

function hasAny(normalized: readonly string[], aliases: readonly string[]): boolean {
  return aliases.some((alias) => normalized.includes(alias));
}

function collectRuleUrls(
  assets: AssetManifestContextValue,
  normalized: readonly string[],
  rules: readonly PriorityRule[],
): readonly string[] {
  const urls: string[] = [];
  for (const rule of rules) {
    if (hasAny(normalized, rule.aliases)) {
      const url = resolveUiIconUrl(assets, rule.iconKey);
      if (url !== undefined && !urls.includes(url)) {
        urls.push(url);
      }
    }
    if (urls.length === MAX_FLANKING_BADGES) {
      break;
    }
  }
  return urls;
}

function collectEldritchPair(assets: AssetManifestContextValue): readonly string[] {
  const urls: string[] = [];
  for (const key of ["exarchicon", "eatericon"]) {
    const url = resolveUiIconUrl(assets, key);
    if (url !== undefined) {
      urls.push(url);
    }
  }
  return urls;
}

function collectPoe1Fallback(
  assets: AssetManifestContextValue,
  normalized: readonly string[],
): readonly string[] {
  for (const rule of POE1_FALLBACK_RULES) {
    if (hasAny(normalized, rule.aliases)) {
      const url = resolveUiIconUrl(assets, rule.iconKey);
      if (url !== undefined) {
        return [url];
      }
    }
  }
  return [];
}

function collectPoe1BadgeUrls(
  assets: AssetManifestContextValue,
  normalized: readonly string[],
): readonly string[] {
  // Eater and Exarch combo takes priority over Fractured and all other influences.
  if (
    hasAny(normalized, ["exarch", "searing exarch"]) &&
    hasAny(normalized, ["eater", "eater of worlds"])
  ) {
    return collectEldritchPair(assets);
  }
  const primary = collectRuleUrls(assets, normalized, POE1_PRIMARY_RULES);
  if (primary.length > EMPTY_COUNT) {
    return primary;
  }
  return collectPoe1Fallback(assets, normalized);
}

interface FlankingBadges {
  readonly leftUrl: string | undefined;
  readonly rightUrl: string | undefined;
}

function collectGameBadgeUrls(
  assets: AssetManifestContextValue,
  normalized: readonly string[],
): readonly string[] {
  if (assets.game === "poe2") {
    return collectRuleUrls(assets, normalized, POE2_BADGE_RULES);
  }
  return collectPoe1BadgeUrls(assets, normalized);
}

/**
 * Resolves up to two flanking influence/special icon URLs for an item header, matching upstream
 * PoB 1 / PoE 2 `SetTooltipHeaderInfluence` rules (one badge mirrors on both flanks).
 */
function resolveItemFlankingBadges(
  assets: AssetManifestContextValue,
  markers: readonly string[],
): FlankingBadges {
  if (assets.manifest === undefined || markers.length === EMPTY_COUNT) {
    return { leftUrl: undefined, rightUrl: undefined };
  }
  const [first, second] = collectGameBadgeUrls(assets, normalizeMarkers(markers));
  return {
    leftUrl: first,
    rightUrl: second ?? first,
  };
}

export { hasAllHeaderSlices, resolveItemFlankingBadges, resolveItemHeaderArt };
export type { ThreeSliceKeys };
