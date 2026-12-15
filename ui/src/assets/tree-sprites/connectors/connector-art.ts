// Orbit radii, tolerances, and upstream scale factors read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Sprites and manifest objects contain mutable DOM handles that the rule rejects.

import { spriteArt, uiImage } from "../sprite-art";
import type { Game } from "../../../backend/types";
import type { TreeSprites } from "../sprite-art";

/** Visual allocation state of a passive tree connector edge. */
type ConnectorState = "Active" | "Intermediate" | "Normal";

/** Ready-to-draw connector texture slice and its natural size in tree units. */
interface ConnectorAsset {
  readonly image: HTMLImageElement;
  readonly sx: number;
  readonly sy: number;
  readonly sw: number;
  readonly sh: number;
  /** Natural tile length (straight) or quadrant size (orbit) in tree units. */
  readonly worldWidth: number;
  /** Natural line thickness (straight) or quadrant size (orbit) in tree units. */
  readonly worldHeight: number;
}

/** Lookup criteria for a curved orbit connector sprite. */
interface OrbitConnectorKey {
  readonly orbit: number;
  readonly state: ConnectorState;
  readonly ascendancy: boolean;
}

/**
 * Upstream `PoE` 1 scales `-3` orbit quadrants and straight line thickness by `2 * 1.33 = 2.66`
 * tree units per sprite pixel, while straight line tile length scales by `1.33`.
 * Upstream `PoE` 2 orbit ONGs are authored directly in tree units (`scaleImage = 1`).
 */
const POE1_CONNECTOR_SCALE = 2.66;
const POE1_LINE_TILE_SCALE = 1.33;

interface ConnectorScale {
  readonly height: number;
  readonly rawHeight?: boolean;
  readonly width: number;
}

const POE1_ORBIT_SCALE: ConnectorScale = {
  height: POE1_CONNECTOR_SCALE,
  width: POE1_CONNECTOR_SCALE,
};
const POE1_STRAIGHT_SCALE: ConnectorScale = {
  height: POE1_CONNECTOR_SCALE,
  rawHeight: true,
  width: POE1_LINE_TILE_SCALE,
};
const UNIT_SCALE: ConnectorScale = { height: 1, width: 1 };

const ORBIT_RADIUS_TOLERANCE = 5;

const POE1_ORBIT_RADII: readonly number[] = [0, 82, 162, 335, 493, 662, 846];
const POE2_ORBIT_RADII: readonly number[] = [0, 82, 162, 335, 493, 662, 846, 251, 1080, 1322];

/**
 * Maps endpoint allocation flags to upstream connector state (`Active` when both endpoints are
 * allocated, otherwise `Normal`). `Intermediate` is reserved for hover-path preview edges.
 */
function connectorState(fromAllocated: boolean, toAllocated: boolean): ConnectorState {
  if (fromAllocated && toAllocated) {
    return "Active";
  }
  return "Normal";
}

/** Resolves the 1-based orbit index matching `radius` in tree units, or `undefined` if unknown. */
function orbitIndexForRadius(game: Game, radius: number): number | undefined {
  let radii = POE1_ORBIT_RADII;
  if (game === "poe2") {
    radii = POE2_ORBIT_RADII;
  }
  for (let index = 1; index < radii.length; index += 1) {
    const candidate = radii[index];
    if (candidate !== undefined && Math.abs(candidate - radius) <= ORBIT_RADIUS_TOLERANCE) {
      return index;
    }
  }
  return undefined;
}

function sheetAsset(
  sprites: TreeSprites,
  key: string,
  scale: ConnectorScale,
): ConnectorAsset | undefined {
  const art = spriteArt(sprites, { category: "line", key });
  if (art === undefined) {
    return undefined;
  }
  const { image, rect } = art;
  let heightPx = rect.orig_h ?? rect.h;
  if (scale.rawHeight === true) {
    heightPx = rect.h;
  }
  return {
    image,
    sh: rect.h,
    sw: rect.w,
    sx: rect.x,
    sy: rect.y,
    worldHeight: heightPx * scale.height,
    worldWidth: (rect.orig_w ?? rect.w) * scale.width,
  };
}

function standaloneAsset(
  sprites: TreeSprites,
  key: string,
  scale: ConnectorScale,
): ConnectorAsset | undefined {
  const image = uiImage(sprites, key);
  if (image === undefined || image.naturalWidth <= 0 || image.naturalHeight <= 0) {
    return undefined;
  }
  return {
    image,
    sh: image.naturalHeight,
    sw: image.naturalWidth,
    sx: 0,
    sy: 0,
    worldHeight: image.naturalHeight * scale.height,
    worldWidth: image.naturalWidth * scale.width,
  };
}

/**
 * The connector art name prefix of the tree version (upstream `connectionArt`), such as
 * `Character`. `PoE` 2 trees before 0.4 have none.
 */
function connectionArt(sprites: TreeSprites, kind: "ascendancy" | "default"): string {
  return sprites.art.connection_art[kind] ?? "";
}

function poe2ConnectorAsset(
  sprites: TreeSprites,
  suffix: string,
  ascendancy: boolean,
): ConnectorAsset | undefined {
  if (ascendancy) {
    const ascKey = `${connectionArt(sprites, "ascendancy")}${suffix}`;
    const ascAsset = standaloneAsset(sprites, ascKey, UNIT_SCALE);
    if (ascAsset !== undefined) {
      return ascAsset;
    }
  }
  return standaloneAsset(sprites, `${connectionArt(sprites, "default")}${suffix}`, UNIT_SCALE);
}

/** Resolves a straight line connector sprite for `state`, or `undefined` when absent or pending. */
function straightConnectorAsset(
  sprites: TreeSprites,
  state: ConnectorState,
  ascendancy: boolean,
): ConnectorAsset | undefined {
  if (sprites.game === "poe2") {
    return poe2ConnectorAsset(sprites, `LineConnector${state}`, ascendancy);
  }
  const key = `LineConnector${state}`;
  return (
    sheetAsset(sprites, key, POE1_STRAIGHT_SCALE) ??
    standaloneAsset(sprites, key, POE1_STRAIGHT_SCALE)
  );
}

/** Resolves a curved orbit connector sprite for `key`, or `undefined` when absent or pending. */
function orbitConnectorAsset(
  sprites: TreeSprites,
  key: OrbitConnectorKey,
): ConnectorAsset | undefined {
  const suffix = `Orbit${key.orbit}${key.state}`;
  if (sprites.game === "poe2") {
    return poe2ConnectorAsset(sprites, suffix, key.ascendancy);
  }
  return sheetAsset(sprites, suffix, POE1_ORBIT_SCALE);
}

export { connectorState, orbitConnectorAsset, orbitIndexForRadius, straightConnectorAsset };
export type { ConnectorAsset, ConnectorState };
