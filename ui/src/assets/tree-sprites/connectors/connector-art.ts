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
 * Upstream `PoE` 1 scales `-3` line/orbit sprites by `1.33 * 2 = 2.66` tree units per sprite pixel.
 * Upstream `PoE` 2 orbit ONGs are authored directly in tree units (`scaleImage = 1`).
 */
const POE1_CONNECTOR_SCALE = 2.66;

const ORBIT_RADIUS_TOLERANCE = 5;

const POE1_ORBIT_RADII: readonly number[] = [0, 82, 162, 335, 493, 662, 846];
const POE2_ORBIT_RADII: readonly number[] = [0, 82, 162, 335, 493, 662, 846, 251, 1080, 1322];

/**
 * Maps endpoint allocation flags to upstream connector state (`Active`, `Intermediate`, `Normal`).
 */
function connectorState(fromAllocated: boolean, toAllocated: boolean): ConnectorState {
  if (fromAllocated && toAllocated) {
    return "Active";
  }
  if (fromAllocated || toAllocated) {
    return "Intermediate";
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

function sheetAsset(sprites: TreeSprites, key: string): ConnectorAsset | undefined {
  const art = spriteArt(sprites, { category: "line", key });
  if (art === undefined) {
    return undefined;
  }
  const { image, rect } = art;
  return {
    image,
    sh: rect.h,
    sw: rect.w,
    sx: rect.x,
    sy: rect.y,
    worldHeight: (rect.orig_h ?? rect.h) * POE1_CONNECTOR_SCALE,
    worldWidth: (rect.orig_w ?? rect.w) * POE1_CONNECTOR_SCALE,
  };
}

function standaloneAsset(
  sprites: TreeSprites,
  key: string,
  scale: number,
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
    worldHeight: image.naturalHeight * scale,
    worldWidth: image.naturalWidth * scale,
  };
}

function poe2ConnectorAsset(
  sprites: TreeSprites,
  suffix: string,
  ascendancy: boolean,
): ConnectorAsset | undefined {
  if (ascendancy) {
    const ascAsset = standaloneAsset(sprites, `CharacterAscendancy${suffix}`, 1);
    if (ascAsset !== undefined) {
      return ascAsset;
    }
  }
  return standaloneAsset(sprites, `Character${suffix}`, 1);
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
  return sheetAsset(sprites, key) ?? standaloneAsset(sprites, key, POE1_CONNECTOR_SCALE);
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
  return sheetAsset(sprites, suffix);
}

export { connectorState, orbitConnectorAsset, orbitIndexForRadius, straightConnectorAsset };
export type { ConnectorAsset, ConnectorState };
