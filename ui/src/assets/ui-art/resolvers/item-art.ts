// Item art key mappings mirror upstream PoB 1 / PoE 2 tooltip asset names.

import type { Game, GameAssetManifest } from "../../../backend/types";
import { resolveUiIconUrl } from "./asset-context-state";

const DOUBLE_LINE_HEIGHT = 46;
const SINGLE_LINE_HEIGHT = 34;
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

function headerHeightFor(rarity: ItemArtRarity): number {
  if (DOUBLE_LINE_RARITIES.has(rarity)) {
    return DOUBLE_LINE_HEIGHT;
  }
  return SINGLE_LINE_HEIGHT;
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
    manifest?.ui_icons[`${runicPrefix}left`] !== undefined;
  if (useRunic) {
    return runicPrefix;
  }
  return `itemsheader${token}`;
}

/**
 * Resolves the 3-slice header and separator keys for an item rarity.
 *
 * Uses `runicitemsheader*` in `PoE` 2 when `isRunic` is set and those keys exist in `ui_icons`.
 */
function resolveItemHeaderArt(
  manifest: GameAssetManifest | undefined,
  input: ItemHeaderArtInput,
): ItemHeaderArt {
  const token = RARITY_TO_TOKEN[input.rarity];
  const prefix = headerPrefixFor(manifest, token, input);
  return {
    headerKeys: {
      height: headerHeightFor(input.rarity),
      left: `${prefix}left`,
      middle: `${prefix}middle`,
      right: `${prefix}right`,
    },
    separatorKey: `itemsseparator${token}`,
  };
}

/** Ordered candidate `ui_icons` keys for each PoE 1 / PoE 2 influence or special marker. */
const BADGE_ICON_KEYS: Readonly<Record<string, readonly string[]>> = {
  breach: ["breachicon"],
  corrupted: ["vaalitemicon"],
  crusader: ["crusadericon"],
  desecrated: ["veileditemsymbol", "veiledicon"],
  "eater of worlds": ["eatericon"],
  elder: ["eldericon"],
  exarch: ["exarchicon"],
  experimented: ["experimentedicon"],
  foulborn: ["breachicon"],
  fractured: ["fracturedicon", "fractureditemsymbol"],
  hunter: ["huntericon"],
  memory: ["memoryicon"],
  mutated: ["vaalitemicon"],
  redeemer: ["redeemericon"],
  "searing exarch": ["exarchicon"],
  shaper: ["shapericon"],
  synthesis: ["synthesisicon"],
  synthesised: ["synthesisicon"],
  "twice corrupted": ["vaalitemicon"],
  vaal: ["vaalitemicon"],
  veiled: ["veiledicon", "veileditemsymbol"],
  vestigial: ["vestigialicon"],
  warlord: ["warlordicon"],
};

function firstBadgeUrl(
  game: Game,
  manifest: GameAssetManifest,
  marker: string,
): string | undefined {
  const keys = BADGE_ICON_KEYS[marker.trim().toLowerCase()];
  if (keys === undefined) {
    return undefined;
  }
  for (const key of keys) {
    const url = resolveUiIconUrl(game, manifest, key);
    if (url !== undefined) {
      return url;
    }
  }
  return undefined;
}

function collectBadgeUrls(
  game: Game,
  manifest: GameAssetManifest,
  markers: readonly string[],
): readonly string[] {
  const urls: string[] = [];
  for (const marker of markers) {
    const url = firstBadgeUrl(game, manifest, marker);
    if (url !== undefined && !urls.includes(url)) {
      urls.push(url);
    }
    if (urls.length === MAX_FLANKING_BADGES) {
      break;
    }
  }
  return urls;
}

interface FlankingBadges {
  readonly leftUrl: string | undefined;
  readonly rightUrl: string | undefined;
}

/**
 * Resolves up to two flanking influence/special icon URLs for an item header, matching in-game PoE
 * tooltips (one badge mirrors on both flanks; two or more show the first on the left and second
 * on the right).
 */
function resolveItemFlankingBadges(
  game: Game,
  manifest: GameAssetManifest | undefined,
  markers: readonly string[],
): FlankingBadges {
  if (manifest === undefined || markers.length === EMPTY_COUNT) {
    return { leftUrl: undefined, rightUrl: undefined };
  }
  const [first, second] = collectBadgeUrls(game, manifest, markers);
  return {
    leftUrl: first,
    rightUrl: second ?? first,
  };
}

export { resolveItemFlankingBadges, resolveItemHeaderArt };
export type { ThreeSliceKeys };
