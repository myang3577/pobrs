// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { ANNOTATION_COLORS, allocatedByItemColor } from "../draw/annotations";
import { COLORS, KIND_COLORS } from "../draw/scene/tree-draw";
import { DUAL_POWER_COLORS } from "../draw/node-power";
import type { Game } from "../../backend/types";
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

const DUAL_POWER_SWATCHES: readonly LineSwatch[] = [
  lineSwatch("Offence (red)", DUAL_POWER_COLORS.offence),
  lineSwatch("Defence (blue)", DUAL_POWER_COLORS.defence),
  lineSwatch("Offence + Defence", DUAL_POWER_COLORS.both),
];

interface ShapeSwatch {
  readonly label: string;
  readonly shape: JSX.Element;
}

const SHAPE_SWATCHES: readonly ShapeSwatch[] = [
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

/** The halos of nodes that items allocate and that timeless jewels change. */
function annotationSwatches(game: Game): readonly ShapeSwatch[] {
  let label = "Anointed";
  if (game === "poe2") {
    label = "Instilled";
  }
  return [
    {
      label,
      shape: (
        <>
          <circle cx="8" cy="8" r="6.5" fill="none" stroke={allocatedByItemColor(game)} />
          <circle cx="8" cy="8" r="3" fill={KIND_COLORS.notable} />
        </>
      ),
    },
    {
      label: "Timeless jewel change",
      shape: (
        <>
          <circle
            cx="8"
            cy="8"
            r="6"
            fill="none"
            stroke={ANNOTATION_COLORS.timeless}
            strokeDasharray="2 2"
          />
          <circle cx="12.5" cy="3.5" r="2" fill={ANNOTATION_COLORS.timelessBadge} />
        </>
      ),
    },
  ];
}

function lineSwatches(dualPower: boolean): readonly LineSwatch[] {
  if (dualPower) {
    return [...LINE_SWATCHES, ...DUAL_POWER_SWATCHES];
  }
  return LINE_SWATCHES;
}

/** Compact key of the colors, node shapes, and annotation halos that the passive tree uses. */
function TreeLegend({
  dualPower = false,
  game,
}: {
  readonly dualPower?: boolean | undefined;
  readonly game: Game;
}): JSX.Element {
  const lines = lineSwatches(dualPower);
  const shapes = [...SHAPE_SWATCHES, ...annotationSwatches(game)];
  return (
    <ul aria-label="Tree legend" className="tree-legend">
      {lines.map(({ color, label, style }) => (
        <li key={label}>
          <span className="legend-swatch" data-color={color} style={style} />
          {label}
        </li>
      ))}
      {shapes.map(({ label, shape }) => (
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
