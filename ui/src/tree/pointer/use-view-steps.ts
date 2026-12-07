// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { Dispatch, SetStateAction } from "react";
import type { Point, ViewTransform } from "../tree-geometry";
import { panBy, zoomAt } from "../tree-geometry";
import { useEffect, useMemo } from "react";
import type { FrameCoalescer } from "./frame-coalescer";
import { frameCoalescer } from "./frame-coalescer";

/** A wheel zoom by `factor` about the screen `point`. `fit` is the view without a custom one. */
interface ZoomStep {
  readonly factor: number;
  readonly point: Point;
  readonly fit: ViewTransform;
}

/** A drag pan from one screen point to another. `fit` is the view without a custom one. */
interface PanStep {
  readonly from: Point;
  readonly to: Point;
  readonly fit: ViewTransform;
}

/** Pan and zoom steps. Trackpads send them faster than the screen refreshes. */
interface ViewSteps {
  readonly pan: FrameCoalescer<PanStep>;
  readonly zoom: FrameCoalescer<ZoomStep>;
}

/** Applies pan and zoom steps at most once for each frame. Steps of one frame merge into one. */
function useViewSteps(setView: Dispatch<SetStateAction<ViewTransform | undefined>>): ViewSteps {
  const steps = useMemo(
    (): ViewSteps => ({
      pan: frameCoalescer<PanStep>(
        (step) => {
          setView((prev) => panBy(prev ?? step.fit, step.from, step.to));
        },
        (older, newer) => ({ ...newer, from: older.from }),
      ),
      zoom: frameCoalescer<ZoomStep>(
        (step) => {
          setView((prev) => zoomAt(prev ?? step.fit, step.factor, step.point));
        },
        (older, newer) => ({ ...newer, factor: older.factor * newer.factor }),
      ),
    }),
    [setView],
  );
  useEffect(
    () => (): void => {
      steps.pan.cancel();
      steps.zoom.cancel();
    },
    [steps],
  );
  return steps;
}

export { useViewSteps };
export type { ZoomStep };
