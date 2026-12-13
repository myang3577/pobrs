import type { SavedTreeView, TreeNodeView } from "../../backend/types";
import type { Size, ViewTransform } from "../tree-geometry";

/** Upstream zooms by this factor for each zoom step: the zoom is `1.2 ** zoomLevel`. */
const ZOOM_BASE = 1.2;

/** The margin around the nodes in the size of the tree of upstream: 10%. */
const TREE_MARGIN = 1.1;

/** The smallest span of the tree, so that one node has a size. */
const MIN_SPAN = 1;

/** The view center is half the view size from its corner. */
const HALF = 2;

/** The camera of upstream: the zoom step, and the offset of the tree from the view center. */
type SavedCamera = Pick<SavedTreeView, "zoom_level" | "zoom_x" | "zoom_y">;

/** The camera of a new build of upstream. */
const DEFAULT_CAMERA: SavedCamera = { zoom_level: 3, zoom_x: 0, zoom_y: 0 };

/**
 * The size of the tree of upstream: the smaller side of the bounds of the nodes, with a margin of
 * 10% (`PassiveTree.size`).
 */
function treeSize(nodes: readonly TreeNodeView[]): number {
  if (nodes.length < MIN_SPAN) {
    return MIN_SPAN;
  }
  const xs = nodes.map((node) => node.x);
  const ys = nodes.map((node) => node.y);
  const span = Math.min(Math.max(...xs) - Math.min(...xs), Math.max(...ys) - Math.min(...ys));
  return Math.max(span, MIN_SPAN) * TREE_MARGIN;
}

/** The scale of zoom step 0: the tree fits the smaller side of the view (`PassiveTreeView`). */
function baseScale(size: Size, nodes: readonly TreeNodeView[]): number {
  return Math.min(size.width, size.height) / treeSize(nodes);
}

/** The camera of upstream that shows the same as `view`. */
function savedCamera(view: ViewTransform, size: Size, nodes: readonly TreeNodeView[]): SavedCamera {
  return {
    zoom_level: Math.log(view.scale / baseScale(size, nodes)) / Math.log(ZOOM_BASE),
    zoom_x: view.offsetX - size.width / HALF,
    zoom_y: view.offsetY - size.height / HALF,
  };
}

/** The view that shows what the camera of upstream shows. */
function cameraView(
  camera: SavedCamera,
  size: Size,
  nodes: readonly TreeNodeView[],
): ViewTransform {
  return {
    offsetX: camera.zoom_x + size.width / HALF,
    offsetY: camera.zoom_y + size.height / HALF,
    scale: baseScale(size, nodes) * ZOOM_BASE ** camera.zoom_level,
  };
}

/** Whether the camera is that of a new build, which the tree shows as its fit view. */
function isDefaultCamera(camera: SavedCamera): boolean {
  return (
    camera.zoom_level === DEFAULT_CAMERA.zoom_level &&
    camera.zoom_x === DEFAULT_CAMERA.zoom_x &&
    camera.zoom_y === DEFAULT_CAMERA.zoom_y
  );
}

export { cameraView, isDefaultCamera, savedCamera };
