// Fixtures mirror the JSON that the Rust commands return. Radii read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { Game, JewelRadiusView } from "../../types";

function radius(
  label: string,
  [inner, outer]: readonly [number, number],
  color: `#${string}`,
): JewelRadiusView {
  return { color, increased: false, inner, label, outer };
}

/** A `PoE` 2 radius of upgraded Time-Lost jewels. */
function increased(label: string, outer: number, color: `#${string}`): JewelRadiusView {
  return { ...radius(`Increased ${label}`, [0, outer], color), increased: true };
}

/** Upstream `PoE` 1 `data.jewelRadii["3_16"]`. */
const POE1_JEWEL_RADII: readonly JewelRadiusView[] = [
  radius("Small", [0, 960], "#bb6600"),
  radius("Medium", [0, 1440], "#66ffcc"),
  radius("Large", [0, 1800], "#2222cc"),
  radius("Very Large", [0, 2400], "#c100ff"),
  radius("Massive", [0, 2880], "#0b9300"),
  radius("Variable", [960, 1320], "#d35400"),
  radius("Variable", [1320, 1680], "#66ffcc"),
  radius("Variable", [1680, 2040], "#2222cc"),
  radius("Variable", [2040, 2400], "#c100ff"),
  radius("Variable", [2400, 2880], "#0b9300"),
];

/** Upstream `PoE` 2 `data.jewelRadii["0_1"]`, with `PassiveTreeJewelDistanceMultiplier` (0.84). */
const POE2_JEWEL_RADII: readonly JewelRadiusView[] = [
  radius("Small", [0, 840], "#bb6600"),
  radius("Medium", [0, 966], "#66ffcc"),
  radius("Large", [0, 1092], "#2222cc"),
  radius("Very Large", [0, 1260], "#c100ff"),
  radius("Variable", [546, 798], "#d35400"),
  radius("Variable", [672, 924], "#66ffcc"),
  radius("Variable", [798, 1050], "#2222cc"),
  radius("Variable", [924, 1176], "#c100ff"),
  radius("Variable", [1050, 1302], "#0b9300"),
  radius("Variable", [1176, 1428], "#ffcc00"),
  radius("Variable", [1386, 1638], "#ff6600"),
  radius("Variable", [1512, 1764], "#0099ff"),
  increased("Small", 1176, "#bb6600"),
  increased("Medium", 1352.4, "#66ffcc"),
  increased("Large", 1528.8, "#2222cc"),
  increased("Very Large", 1764, "#c100ff"),
];

const DEMO_JEWEL_RADII: Readonly<Record<Game, readonly JewelRadiusView[]>> = {
  poe1: POE1_JEWEL_RADII,
  poe2: POE2_JEWEL_RADII,
};

export { DEMO_JEWEL_RADII };
