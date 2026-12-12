// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { useEffect, useState } from "react";

/** Text height of the notes of upstream `NotesTab`, and its limits in `EditControl:ZoomText`. */
const DEFAULT_SIZE = 16;
const MIN_SIZE = 10;
const MAX_SIZE = 100;
const STEP = 1;
const NO_SCROLL = 0;

type Zoom = "+" | "-" | "0";

/** The zoom of a key with Ctrl or Cmd: `+` (or `=` on the same key), `-`, and `0`. */
const ZOOM_KEYS: ReadonlyMap<string, Zoom> = new Map([
  ["+", "+"],
  ["=", "+"],
  ["-", "-"],
  ["0", "0"],
]);

/** The text height after a zoom, as upstream `EditControl:ZoomText`. */
function zoomed(size: number, zoom: Zoom): number {
  if (zoom === "0") {
    return DEFAULT_SIZE;
  }
  let next = size - STEP;
  if (zoom === "+") {
    next = size + STEP;
  }
  return Math.min(Math.max(next, MIN_SIZE), MAX_SIZE);
}

/** The zoom of a key or wheel event. `undefined` when it does not zoom. */
function eventZoom(event: KeyboardEvent | WheelEvent): Zoom | undefined {
  if (!(event.ctrlKey || event.metaKey) || event.altKey) {
    return undefined;
  }
  if (event instanceof KeyboardEvent) {
    return ZOOM_KEYS.get(event.key);
  }
  if (event.deltaY === NO_SCROLL) {
    return undefined;
  }
  // As upstream, the wheel up zooms in.
  if (event.deltaY < NO_SCROLL) {
    return "+";
  }
  return "-";
}

interface NotesZoom {
  /** Text height in pixels. */
  readonly size: number;
  /** Takes the element whose keys and Ctrl+wheel zoom. */
  readonly zoomTarget: (element: HTMLElement | null) => void;
}

/** Ctrl or Cmd and `+`, `-`, `0`, or the mouse wheel zoom the notes, as upstream. */
function useNotesZoom(): NotesZoom {
  const [size, setSize] = useState(DEFAULT_SIZE);
  const [element, setElement] = useState<HTMLElement | null>();
  useEffect(() => {
    function onZoomEvent(event: KeyboardEvent | WheelEvent): void {
      const zoom = eventZoom(event);
      if (zoom !== undefined) {
        // The listener is not passive, so that the webview does not zoom the page too.
        event.preventDefault();
        setSize((current) => zoomed(current, zoom));
      }
    }
    element?.addEventListener("keydown", onZoomEvent);
    element?.addEventListener("wheel", onZoomEvent, { passive: false });
    return (): void => {
      element?.removeEventListener("keydown", onZoomEvent);
      element?.removeEventListener("wheel", onZoomEvent);
    };
  }, [element]);
  return { size, zoomTarget: setElement };
}

export { useNotesZoom };
