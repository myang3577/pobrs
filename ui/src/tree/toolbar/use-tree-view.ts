// Zoom factors and the canvas center are plain numbers.
/* oxlint-disable eslint/no-magic-numbers */

import type { Dispatch, SetStateAction } from "react";
import type { Point, Size, ViewTransform } from "../tree-geometry";
import { centerOn, fitTransform, zoomAt } from "../tree-geometry";
import { useCallback, useMemo, useState } from "react";
import type { TreeNodeView } from "../../backend/types";

/** Scale factor of one click on a zoom button. */
const ZOOM_STEP = 1.25;

interface TreeView {
  /** The transform that fits the tree in the canvas. */
  readonly fit: ViewTransform;
  /** The transform that the canvas shows. It is `fit` until the user pans or zooms. */
  readonly view: ViewTransform;
  readonly setView: Dispatch<SetStateAction<ViewTransform | undefined>>;
  readonly handleZoomIn: () => void;
  readonly handleZoomOut: () => void;
  /** Fits the tree in the canvas again. */
  readonly handleReset: () => void;
  /** Pans so that the point is at the center of the canvas. The zoom stays. */
  readonly handleCenterOn: (target: Point) => void;
}

/** The view of the tree canvas, with the zoom buttons about the canvas center. */
function useTreeView(nodes: readonly TreeNodeView[], size: Size): TreeView {
  const fit = useMemo(() => fitTransform(nodes, size), [nodes, size]);
  const [custom, setCustom] = useState<ViewTransform>();
  const view = custom ?? fit;
  const zoomBy = useCallback(
    (factor: number) => {
      // The updater reads the latest view, also when two clicks happen before a render.
      setCustom((prev) => zoomAt(prev ?? fit, factor, { x: size.width / 2, y: size.height / 2 }));
    },
    [fit, size],
  );
  const handleZoomIn = useCallback(() => {
    zoomBy(ZOOM_STEP);
  }, [zoomBy]);
  const handleZoomOut = useCallback(() => {
    zoomBy(1 / ZOOM_STEP);
  }, [zoomBy]);
  const handleReset = useCallback(() => {
    setCustom(undefined);
  }, []);
  const handleCenterOn = useCallback(
    (target: Point) => {
      setCustom((prev) => centerOn(prev ?? fit, target, size));
    },
    [fit, size],
  );
  return {
    fit,
    handleCenterOn,
    handleReset,
    handleZoomIn,
    handleZoomOut,
    setView: setCustom,
    view,
  };
}

export { useTreeView };
