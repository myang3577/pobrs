// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { COLORS, KIND_COLORS } from "../draw/tree-draw";
import type { JSX } from "react";
import { WEAPON_SET_COLORS } from "../draw/weapon-sets";

interface LineSwatch {
  readonly label: string;
  readonly color: string;
  readonly style: { readonly background: string };
}

function lineSwatch(label: string, color: string): LineSwatch {
  return { color, label, style: { background: color } };
}

const LINE_SWATCHES: readonly LineSwatch[] = [
  lineSwatch("Main allocated", COLORS.allocatedEdge),
  lineSwatch("Weapon set 1", WEAPON_SET_COLORS[1].edge),
  lineSwatch("Weapon set 2", WEAPON_SET_COLORS[2].edge),
  lineSwatch("Path preview", COLORS.path),
];

const SHAPE_SWATCHES: readonly { readonly label: string; readonly shape: JSX.Element }[] = [
  {
    label: "Keystone",
    shape: <polygon points="8,1 15,8 8,15 1,8" fill="none" stroke={KIND_COLORS.keystone} />,
  },
  {
    label: "Notable",
    shape: (
      <>
        <circle cx="8" cy="8" r="7" fill="none" stroke={KIND_COLORS.notable} />
        <circle cx="8" cy="8" r="4" fill={KIND_COLORS.notable} />
      </>
    ),
  },
  {
    label: "Mastery",
    shape: (
      <polygon
        points="8,1 9.5,6.5 15,8 9.5,9.5 8,15 6.5,9.5 1,8 6.5,6.5"
        fill={KIND_COLORS.mastery}
      />
    ),
  },
  {
    label: "Jewel socket",
    shape: (
      <>
        <circle cx="8" cy="8" r="7" fill="none" stroke={KIND_COLORS.socket} />
        <circle cx="8" cy="8" r="2.5" fill={KIND_COLORS.socket} />
      </>
    ),
  },
];

/** Compact key of the colors and node shapes that the passive tree uses. */
function TreeLegend(): JSX.Element {
  return (
    <ul aria-label="Tree legend" className="tree-legend">
      {LINE_SWATCHES.map(({ color, label, style }) => (
        <li key={label}>
          <span className="legend-swatch" data-color={color} style={style} />
          {label}
        </li>
      ))}
      {SHAPE_SWATCHES.map(({ label, shape }) => (
        <li key={label}>
          <svg aria-hidden="true" width="16" height="16" viewBox="0 0 16 16" strokeWidth="1.5">
            {shape}
          </svg>
          {label}
        </li>
      ))}
    </ul>
  );
}

export { TreeLegend };
