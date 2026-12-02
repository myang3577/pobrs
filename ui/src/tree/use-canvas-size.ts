// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { useEffect, useState } from "react";
import type { RefObject } from "react";
import type { Size } from "./tree-geometry";

const DEFAULT_SIZE: Size = { height: 600, width: 800 };

/** Tracks the CSS size of a canvas. It falls back to a default where layout does not exist. */
function useCanvasSize(canvas: RefObject<HTMLCanvasElement | null>): Size {
  const [size, setSize] = useState<Size>(DEFAULT_SIZE);
  useEffect(() => {
    function measure(): void {
      const element = canvas.current;
      if (element !== null && element.clientWidth > 0 && element.clientHeight > 0) {
        setSize({ height: element.clientHeight, width: element.clientWidth });
      }
    }
    const frame = requestAnimationFrame(measure);
    window.addEventListener("resize", measure);
    return (): void => {
      cancelAnimationFrame(frame);
      window.removeEventListener("resize", measure);
    };
  }, [canvas]);
  return size;
}

export { useCanvasSize };
