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
  heatmapColors,
  powerColor,
  powerColors,
} from "./node-power";
import type { NodePowerEntry, NodePowerResult, TreeNodeView } from "../../backend/types";
import { describe, expect, it, vi } from "vitest";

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
      new Map([
        [1, 5],
        [2, Number.NaN],
      ]),
    );

    expect(powerColor(Number.NaN, 10)).toBeUndefined();
    expect(powerColor(Number.POSITIVE_INFINITY, 10)).toBeUndefined();
    expect([...colors.keys()]).toStrictEqual([1]);
  });
});

function entry(nodeId: number, power: number, overrides: Partial<NodePowerEntry>): NodePowerEntry {
  return {
    allocated: false,
    defence: null,
    mastery_effect: null,
    node_id: nodeId,
    per_point: power,
    per_point_text: "",
    points: 1,
    power,
    power_text: "",
    ...overrides,
  };
}

function life(entries: readonly NodePowerEntry[]): NodePowerResult {
  return {
    clusters: [],
    entries,
    lower_is_better: false,
    request: { max_depth: null, metric: { kind: "stat", stat: "Life" }, weapon_set: 0 },
  };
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

describe("heatmap colors", () => {
  it("scales the power of the unallocated nodes, and a mastery shows its best effect", () => {
    const result = life([
      entry(1, 20, {}),
      entry(2, -6, {}),
      entry(3, 5, { mastery_effect: 31 }),
      entry(3, 10, { mastery_effect: 32 }),
      entry(4, -50, { allocated: true }),
    ]);

    expect([...heatmapColors(result)]).toStrictEqual([
      [1, powerColor(20, 20)],
      [2, powerColor(-6, 20)],
      [3, powerColor(10, 20)],
    ]);
    expect(heatmapColors(life([])).size).toBe(0);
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

  it("blends the offence and defence of each node of Offence/Defence", () => {
    const result: NodePowerResult = {
      ...life([
        entry(1, 0.2, { defence: 0 }),
        entry(2, 0.1, { defence: 0.4 }),
        entry(3, 0, { defence: 0.4 }),
        entry(4, -0.05, { defence: 0 }),
      ]),
      request: { max_depth: null, metric: { kind: "offence_defence" }, weapon_set: 0 },
    };

    const colors = heatmapColors(result);

    expect(colors.get(1)).toBe(DUAL_POWER_COLORS.offence);
    expect(colors.get(3)).toBe(DUAL_POWER_COLORS.defence);
    expect(colors.has(4)).toBe(false);
    expect(colors.get(2)).toBe(dualPowerColor(0.1, 0.4, { defence: 0.4, offence: 0.2 }));
    expect(dualPowerColors(new Map(), new Map()).size).toBe(0);
  });
});
