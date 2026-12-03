// Fake 2D canvas context for tests. It records the rings that the tree draws.

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// The fake implements only the drawing calls of the tree.
/* oxlint-disable typescript/no-unsafe-type-assertion */

import { vi } from "vitest";

interface RecordedRing {
  readonly x: number;
  readonly y: number;
  readonly radius: number;
  readonly color: string;
}

interface FakeCanvas {
  readonly context: CanvasRenderingContext2D;
  /** The strokes of full circles, in draw order. */
  readonly rings: RecordedRing[];
}

function noop(): void {
  // Drawing calls that the tests do not check.
}

class FakePath2D {
  moveTo = noop;
  lineTo = noop;
  arc = noop;
}

/** Replaces `Path2D` and `getContext`. The setup file restores the spies after each test. */
function installFakeCanvas(): FakeCanvas {
  vi.stubGlobal("Path2D", FakePath2D);
  const rings: RecordedRing[] = [];
  const state: { strokeStyle: string; arc: Omit<RecordedRing, "color"> } = {
    arc: { radius: 0, x: 0, y: 0 },
    strokeStyle: "",
  };
  const context = new Proxy(state, {
    get(target, property): unknown {
      if (property === "arc") {
        return (x: number, y: number, radius: number): void => {
          target.arc = { radius, x, y };
        };
      }
      if (property === "stroke") {
        // A stroke with a path is an edge. A stroke without one ends an arc.
        return (...path: unknown[]): void => {
          if (path.length === 0) {
            rings.push({ ...target.arc, color: target.strokeStyle });
          }
        };
      }
      if (property in target) {
        return Reflect.get(target, property);
      }
      return noop;
    },
    set(target, property, value: string): boolean {
      Object.assign(target, { [property]: value });
      return true;
    },
  }) as unknown as CanvasRenderingContext2D;
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(context);
  return { context, rings };
}

export { installFakeCanvas };
export type { FakeCanvas };
