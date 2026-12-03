// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { useEffect, useState } from "react";
import type { RefObject } from "react";
import type { Size } from "./tree-geometry";

const DEFAULT_SIZE: Size = { height: 600, width: 800 };

function observeElement(
  element: HTMLElement | null,
  applySize: (width: number, height: number) => void,
  measure: () => void,
): (() => void) | undefined {
  if (element === null || typeof ResizeObserver === "undefined") {
    return undefined;
  }
  const observer = new ResizeObserver((entries) => {
    const [entry] = entries;
    if (entry !== undefined && entry.contentRect.width > 0 && entry.contentRect.height > 0) {
      applySize(entry.contentRect.width, entry.contentRect.height);
      return;
    }
    measure();
  });
  observer.observe(element);
  return (): void => {
    observer.disconnect();
  };
}

/** Tracks the CSS size of the canvas container using `ResizeObserver` with a safe fallback. */
function useCanvasSize(container: RefObject<HTMLElement | null>): Size {
  const [size, setSize] = useState<Size>(DEFAULT_SIZE);
  useEffect(() => {
    function applySize(width: number, height: number): void {
      if (width > 0 && height > 0) {
        setSize((prev) => {
          if (prev.width === width && prev.height === height) {
            return prev;
          }
          return { height, width };
        });
      }
    }
    function measure(): void {
      const element = container.current;
      if (element !== null) {
        applySize(element.clientWidth, element.clientHeight);
      }
    }
    const frame = requestAnimationFrame(measure);
    window.addEventListener("resize", measure);
    const disconnect = observeElement(container.current, applySize, measure);
    return (): void => {
      cancelAnimationFrame(frame);
      window.removeEventListener("resize", measure);
      disconnect?.();
    };
  }, [container]);
  return size;
}

export { useCanvasSize };
