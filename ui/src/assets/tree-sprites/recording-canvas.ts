// Test fixture: a canvas context that records what the tree draws.

// Indexes, zero, and one read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// A ternary picks one of two argument lists more clearly than a branch.
/* oxlint-disable eslint/no-ternary */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// The fake implements only the parts of the context that the drawing code reads.
/* oxlint-disable typescript/no-unsafe-type-assertion */

interface DrawImageCall {
  readonly src: string;
  readonly sx: number;
  readonly sy: number;
  readonly sw: number;
  readonly sh: number;
  readonly dx: number;
  readonly dy: number;
  readonly dw: number;
  readonly dh: number;
  /** The `globalAlpha` of the context at the call. */
  readonly alpha: number;
  /** The vertical scale of the transform at the call: -1 inside a vertical flip. */
  readonly flipY: number;
  /** Accumulated canvas rotation in radians at the call. */
  readonly rotation: number;
}

interface RecordingCanvas {
  readonly context: CanvasRenderingContext2D;
  readonly images: DrawImageCall[];
  readonly clips: number[];
  readonly patterns: string[];
  readonly fills: string[];
}

/** A context that records `drawImage`, clips, patterns, and fills. Other calls do nothing. */
function recordingCanvas(): RecordingCanvas {
  const images: DrawImageCall[] = [];
  const clips: number[] = [];
  const patterns: string[] = [];
  const fills: string[] = [];
  const flips: number[] = [1];
  const rotations: number[] = [0];
  const state: Record<string | symbol, unknown> = {};
  const calls: Record<string, (...args: never[]) => unknown> = {
    clip: () => clips.push(clips.length),
    createPattern: (image: HTMLImageElement) => {
      patterns.push(image.src);
      return { setTransform: (): void => undefined };
    },
    drawImage: (image: HTMLImageElement, ...args: number[]) => {
      const [sx = 0, sy = 0, sw = 0, sh = 0, dx = 0, dy = 0, dw = 0, dh = 0] =
        args.length === 8 ? args : [0, 0, 0, 0, ...args];
      images.push({
        alpha: typeof state["globalAlpha"] === "number" ? state["globalAlpha"] : 1,
        dh,
        dw,
        dx,
        dy,
        flipY: flips.at(-1) ?? 1,
        rotation: rotations.at(-1) ?? 0,
        sh,
        src: image.src,
        sw,
        sx,
        sy,
      });
    },
    fill: () => {
      if (typeof state["fillStyle"] === "string") {
        fills.push(state["fillStyle"]);
      }
    },
    restore: () => {
      flips.pop();
      rotations.pop();
    },
    rotate: (angle: number) => {
      rotations.push((rotations.pop() ?? 0) + angle);
    },
    save: () => {
      flips.push(flips.at(-1) ?? 1);
      rotations.push(rotations.at(-1) ?? 0);
    },
    scale: (_x: number, y: number) => flips.push((flips.pop() ?? 1) * y),
  };
  const context = new Proxy(state, {
    get(target, property): unknown {
      if (typeof property === "string" && property in calls) {
        return calls[property];
      }
      if (property in target) {
        return target[property];
      }
      return (): void => undefined;
    },
    set(target, property, value: unknown): boolean {
      target[property] = value;
      return true;
    },
  }) as unknown as CanvasRenderingContext2D;
  return { clips, context, fills, images, patterns };
}

export { recordingCanvas };
export type { RecordingCanvas };
