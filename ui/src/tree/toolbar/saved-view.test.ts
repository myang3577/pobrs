import { cameraView, isDefaultCamera, savedCamera } from "./saved-view";
import { describe, expect, it } from "vitest";
import { treeNodeView } from "../../testing/fixtures/tree-node";

// The bounds are 1000 by 2000, so the tree size of upstream is 1000 * 1.1.
const NODES = [
  treeNodeView({ id: 1, x: -500, y: -1000 }),
  treeNodeView({ id: 2, x: 500, y: 1000 }),
];
const SIZE = { height: 600, width: 800 };
const TREE_SIZE = 1100;
const ZOOM_BASE = 1.2;
const CAMERA = { zoom_level: 3, zoom_x: 40, zoom_y: -20 };
const OTHER_CAMERA = { zoom_level: 4.5, zoom_x: -120, zoom_y: 75 };
const NEW_BUILD_CAMERA = { zoom_level: 3, zoom_x: 0, zoom_y: 0 };
const MOVED_CAMERA = { zoom_level: 3, zoom_x: 1, zoom_y: 0 };
// The tree center is 40 pixels right of and 20 pixels above the view center.
const OFFSET = { x: 440, y: 280 };

describe("the saved camera of the tree", () => {
  it("shows the zoom and the offset as upstream draws them", () => {
    const view = cameraView(CAMERA, SIZE, NODES);
    // `min(width, height) / tree.size * 1.2 ^ zoomLevel`, with the offset from the view center.
    expect(view.scale).toBeCloseTo((SIZE.height / TREE_SIZE) * ZOOM_BASE ** CAMERA.zoom_level);
    expect(view.offsetX).toBe(OFFSET.x);
    expect(view.offsetY).toBe(OFFSET.y);
  });

  it("saves the camera that shows the same view", () => {
    const saved = savedCamera(cameraView(OTHER_CAMERA, SIZE, NODES), SIZE, NODES);
    expect(saved.zoom_level).toBeCloseTo(OTHER_CAMERA.zoom_level);
    expect(saved.zoom_x).toBeCloseTo(OTHER_CAMERA.zoom_x);
    expect(saved.zoom_y).toBeCloseTo(OTHER_CAMERA.zoom_y);
  });

  it("knows the camera of a new build", () => {
    expect(isDefaultCamera(NEW_BUILD_CAMERA)).toBe(true);
    expect(isDefaultCamera(MOVED_CAMERA)).toBe(false);
  });
});
