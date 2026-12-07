// Test fixtures: a `PoE` 1 manifest with the connector line sheet.

// Sprite origins and sizes read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Sprite rectangles use the `w` and `h` names of the Rust JSON contract.
/* oxlint-disable eslint/id-length */

import type { GameAssetManifest, SpriteRect } from "../../../backend/types";
import { manifestOf, poe1Sprites } from "../sprite-fixtures";

/** A sprite of the `PoE` 1 connector line sheet. */
function lineRect(origin: readonly [number, number], size: readonly [number, number]): SpriteRect {
  return { h: size[1], sheet: "tree/line-3.png", w: size[0], x: origin[0], y: origin[1] };
}

/** A `PoE` 1 manifest with the line sheet of the straight and orbit 2 connectors. */
function poe1ConnectorManifest(): GameAssetManifest {
  const sprites = poe1Sprites();
  sprites["line"] = {
    LineConnectorActive: lineRect([0, 12], [550, 13]),
    LineConnectorIntermediate: lineRect([0, 1112], [550, 13]),
    LineConnectorNormal: lineRect([0, 562], [550, 13]),
    Orbit2Active: lineRect([479, 479], [70, 70]),
    Orbit2Intermediate: lineRect([479, 1580], [70, 70]),
    Orbit2Normal: lineRect([479, 1029], [70, 70]),
  };
  return manifestOf("poe1", sprites);
}

export { lineRect, poe1ConnectorManifest };
