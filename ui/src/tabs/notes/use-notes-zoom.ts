// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { useEffect, useState } from "react";
import type { TabDrafts } from "../../state/use-tab-drafts";
import { useKeptDraft } from "../../state/use-tab-drafts";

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

interface NotesZoomOptions {
  readonly drafts: TabDrafts;
  /** The build generation. The zoom resets when the build changes, as in upstream. */
  readonly buildGeneration: number;
}

/**
 * Ctrl or Cmd and `+`, `-`, `0`, or the mouse wheel zoom the notes, as upstream. The size stays
 * when the user opens another tab.
 */
function useNotesZoom({ drafts, buildGeneration }: NotesZoomOptions): NotesZoom {
  const [size, setSize] = useKeptDraft({
    initial: () => DEFAULT_SIZE,
    isSaved: (value) => value === DEFAULT_SIZE,
    scope: String(buildGeneration),
    slot: drafts.notesZoom,
  });
  const [element, setElement] = useState<HTMLElement | null>();
  useEffect(() => {
    function onZoomEvent(event: KeyboardEvent | WheelEvent): void {
      const zoom = eventZoom(event);
      if (zoom !== undefined) {
        // The listener is not passive, so that the webview does not zoom the page too.
        event.preventDefault();
        setSize(zoomed(size, zoom));
      }
    }
    element?.addEventListener("keydown", onZoomEvent);
    element?.addEventListener("wheel", onZoomEvent, { passive: false });
    return (): void => {
      element?.removeEventListener("keydown", onZoomEvent);
      element?.removeEventListener("wheel", onZoomEvent);
    };
  }, [element, size, setSize]);
  return { size, zoomTarget: setElement };
}

export { useNotesZoom };
