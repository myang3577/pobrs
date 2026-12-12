// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

// Deltas and coordinates read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Mock canvas context methods are plain functions in tests.
/* oxlint-disable typescript/no-unsafe-type-assertion */

import {
  DUAL_POWER_COLORS,
  FOCUS_COLOR,
  POWER_COLORS,
  drawPowerFocus,
  drawPowerRings,
  dualPowerColor,
  dualPowerColors,
  powerColor,
  powerColors,
  powerScore,
} from "./node-power";
import type { NodePowerResult, TreeNodeView } from "../../backend/types";
import { describe, expect, it, vi } from "vitest";
import type { PowerMode } from "./node-power";

function makeNode(id: number, x: number): TreeNodeView {
  return {
    ascendancy: false,
    ascendancy_name: null,
    granted_skills: [],
    id,
    kind: "notable",
    mastery_effects: [],
    name: `N${id}`,
    stats: [],
    threshold_attributes: [],
    unsupported_lines: [],
    x,
    y: 0,
  };
}

describe("node power colors", () => {
  it("uses a symmetric diverging scale with a distinct neutral zero", () => {
    const scale = [-10, -1, 0, 1, 10].map((delta) => powerColor(delta, 10));

    expect(scale).toStrictEqual([
      "rgb(229, 72, 77)",
      "rgb(203, 141, 150)",
      POWER_COLORS.neutral,
      "rgb(134, 197, 168)",
      "rgb(63, 208, 122)",
    ]);
  });

  it("gives no color to unavailable deltas", () => {
    const colors = powerColors(
      {
        baseline_value: 50,
        entries: [
          { delta: 5, node_id: 1, points: 1 },
          { delta: Number.NaN, node_id: 2, points: 1 },
        ],
        max_abs_delta: 5,
        stat: "life",
      },
      "total",
    );

    expect(powerColor(Number.NaN, 10)).toBeUndefined();
    expect(powerColor(Number.POSITIVE_INFINITY, 10)).toBeUndefined();
    expect([...colors.keys()]).toStrictEqual([1]);
  });
});

const PER_POINT_RESULT: NodePowerResult = {
  baseline_value: 100,
  entries: [
    { delta: 20, node_id: 1, points: 4 },
    { delta: 10, node_id: 2, points: 1 },
    { delta: -6, node_id: 3, points: 0 },
  ],
  max_abs_delta: 20,
  stat: "life",
};

function scores(mode: PowerMode): number[] {
  return PER_POINT_RESULT.entries.map((entry) => powerScore(entry, mode));
}

/** A canvas context that logs the color of each stroke. */
function strokeLog(strokes: string[]): CanvasRenderingContext2D {
  const ctx = {
    arc: vi.fn<() => void>(),
    beginPath: vi.fn<() => void>(),
    lineWidth: 0,
    restore: vi.fn<() => void>(),
    save: vi.fn<() => void>(),
    shadowBlur: 0,
    shadowColor: "",
    stroke(): void {
      strokes.push(ctx.strokeStyle);
    },
    strokeStyle: "",
  };
  return ctx as unknown as CanvasRenderingContext2D;
}

const NODE_BY_ID = new Map([
  [1, makeNode(1, 50)],
  [2, makeNode(2, 100)],
]);
const VIEW = { offsetX: 0, offsetY: 100, scale: 1 };
const SIZE = { height: 200, width: 200 };

describe("power per point", () => {
  it("divides the delta by the path points, with at least one point", () => {
    expect(scores("per_point")).toStrictEqual([5, 10, -6]);
    expect(scores("total")).toStrictEqual([20, 10, -6]);
  });

  it("rescales the rings to the largest score of the mode", () => {
    expect([...powerColors(PER_POINT_RESULT, "total")]).toStrictEqual([
      [1, powerColor(20, 20)],
      [2, powerColor(10, 20)],
      [3, powerColor(-6, 20)],
    ]);
    expect([...powerColors(PER_POINT_RESULT, "per_point")]).toStrictEqual([
      [1, powerColor(5, 10)],
      [2, powerColor(10, 10)],
      [3, powerColor(-6, 10)],
    ]);
    expect(powerColors(undefined, "per_point").size).toBe(0);
  });
});

describe("power rings", () => {
  it("draws one ring per unallocated candidate and skips allocated nodes", () => {
    const strokes: string[] = [];
    drawPowerRings(strokeLog(strokes), {
      allocated: new Set([2]),
      nodeById: NODE_BY_ID,
      power: new Map([
        [1, "rgb(1, 2, 3)"],
        [2, "rgb(4, 5, 6)"],
        [3, "rgb(7, 8, 9)"],
      ]),
      size: SIZE,
      view: VIEW,
    });

    expect(strokes).toStrictEqual(["rgb(1, 2, 3)"]);
  });

  it("draws the focus ring of a known focused node only", () => {
    const strokes: string[] = [];
    const state = { allocated: new Set<number>(), nodeById: NODE_BY_ID, size: SIZE, view: VIEW };
    drawPowerFocus(strokeLog(strokes), { ...state, focusedId: 2 });
    drawPowerFocus(strokeLog(strokes), { ...state, focusedId: 9 });
    drawPowerFocus(strokeLog(strokes), state);

    expect(strokes).toStrictEqual([FOCUS_COLOR]);
  });
});

describe("dual offence and defence power colors", () => {
  it("blends red for pure offence, blue for pure defence, and magenta for both", () => {
    const max = { defence: 100, offence: 100 };
    expect(dualPowerColor(100, 0, max)).toBe("rgb(255, 92, 0)");
    expect(dualPowerColor(0, 100, max)).toBe("rgb(0, 92, 255)");
    expect(dualPowerColor(100, 100, max)).toBe("rgb(255, 185, 255)");
    expect([
      dualPowerColor(100, 0, max),
      dualPowerColor(0, 100, max),
      dualPowerColor(100, 100, max),
    ]).toStrictEqual([
      DUAL_POWER_COLORS.offence,
      DUAL_POWER_COLORS.defence,
      DUAL_POWER_COLORS.both,
    ]);
    expect([dualPowerColor(0, 0, max), dualPowerColor(Number.NaN, 50, max)]).toStrictEqual([
      undefined,
      undefined,
    ]);
  });

  it("merges offence and defence results across total and per-point modes", () => {
    const offence: NodePowerResult = {
      baseline_value: 1000,
      entries: [
        { delta: 200, node_id: 1, points: 2 },
        { delta: 100, node_id: 2, points: 1 },
        { delta: -50, node_id: 4, points: 1 },
      ],
      max_abs_delta: 200,
      stat: "combined_dps",
    };
    const defence: NodePowerResult = {
      baseline_value: 5000,
      entries: [
        { delta: 400, node_id: 2, points: 1 },
        { delta: 400, node_id: 3, points: 4 },
      ],
      max_abs_delta: 400,
      stat: "ehp",
    };
    const total = dualPowerColors(offence, defence, "total");
    const perPoint = dualPowerColors(offence, defence, "per_point");
    expect(total.get(1)).toBe(DUAL_POWER_COLORS.offence);
    expect(total.get(3)).toBe(DUAL_POWER_COLORS.defence);
    expect(total.has(4)).toBe(false);
    expect(perPoint.get(2)).toBe(DUAL_POWER_COLORS.both);
    expect(perPoint.get(3)).not.toBe(DUAL_POWER_COLORS.defence);
  });
});
