// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

// Deltas and coordinates read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Mock canvas context methods are plain functions in tests.
/* oxlint-disable typescript/no-unsafe-type-assertion */

import { POWER_COLORS, drawPowerRings, powerColor, powerColors } from "./node-power";
import { describe, expect, it, vi } from "vitest";
import type { TreeNodeView } from "../../backend/types";

function makeNode(id: number, x: number): TreeNodeView {
  return {
    ascendancy: false,
    ascendancy_name: null,
    id,
    kind: "notable",
    mastery_effects: [],
    name: `N${id}`,
    stats: [],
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
    const colors = powerColors({
      entries: [
        { delta: 5, node_id: 1, points: 1 },
        { delta: Number.NaN, node_id: 2, points: 1 },
      ],
      max_abs_delta: 5,
      stat: "life",
    });

    expect(powerColor(Number.NaN, 10)).toBeUndefined();
    expect(powerColor(Number.POSITIVE_INFINITY, 10)).toBeUndefined();
    expect([...colors.keys()]).toStrictEqual([1]);
  });
});

describe("power rings", () => {
  it("draws one ring per unallocated candidate and skips allocated nodes", () => {
    const strokes: string[] = [];
    const ctx = {
      arc: vi.fn<() => void>(),
      beginPath: vi.fn<() => void>(),
      lineWidth: 0,
      restore: vi.fn<() => void>(),
      save: vi.fn<() => void>(),
      stroke(): void {
        strokes.push(ctx.strokeStyle);
      },
      strokeStyle: "",
    };
    drawPowerRings(ctx as unknown as CanvasRenderingContext2D, {
      allocated: new Set([2]),
      nodeById: new Map([
        [1, makeNode(1, 50)],
        [2, makeNode(2, 100)],
      ]),
      power: new Map([
        [1, "rgb(1, 2, 3)"],
        [2, "rgb(4, 5, 6)"],
        [3, "rgb(7, 8, 9)"],
      ]),
      size: { height: 200, width: 200 },
      view: { offsetX: 0, offsetY: 100, scale: 1 },
    });

    expect(strokes).toStrictEqual(["rgb(1, 2, 3)"]);
  });
});
