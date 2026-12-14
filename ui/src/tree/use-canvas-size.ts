// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { useLayoutEffect, useState } from "react";
import type { RefObject } from "react";
import type { Size } from "./tree-geometry";

/** The size before the first measurement. A view of zero size waits for the real size. */
const UNMEASURED_SIZE: Size = { height: 0, width: 0 };
/** The size of a container without layout, as in tests without a browser. */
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

/** The size of the container, or the default size when it has no layout. */
function firstSize(element: HTMLElement | null): Size {
  if (element === null || element.clientWidth <= 0 || element.clientHeight <= 0) {
    return DEFAULT_SIZE;
  }
  return { height: element.clientHeight, width: element.clientWidth };
}

/**
 * Tracks the CSS size of the canvas container using `ResizeObserver` with a safe fallback. The
 * first measurement is before the first paint, so that no input sees a size other than the real
 * one.
 */
function useCanvasSize(container: RefObject<HTMLElement | null>): Size {
  const [size, setSize] = useState<Size>(UNMEASURED_SIZE);
  useLayoutEffect(() => {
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
    const element = container.current;
    const first = firstSize(element);
    applySize(first.width, first.height);
    window.addEventListener("resize", measure);
    const disconnect = observeElement(element, applySize, measure);
    return (): void => {
      window.removeEventListener("resize", measure);
      disconnect?.();
    };
  }, [container]);
  return size;
}

export { useCanvasSize };
