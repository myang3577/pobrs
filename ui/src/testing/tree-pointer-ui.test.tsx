// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { currentBuild, nodePoint, openTab, renderLoadedPoe1 } from "./test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen } from "@testing-library/react";

describe("tree pointer", () => {
  it("clears a stale node hover diff on toggle, ignores non-left clicks, and clears hover on wheel", async () => {
    const client = await renderLoadedPoe1();
    openTab("Tree");
    const canvas = await screen.findByLabelText("Passive tree");
    const point = await nodePoint("keystone");

    // Non-left mouse buttons do not allocate.
    fireEvent.mouseDown(canvas, { ...point, button: 2 });
    fireEvent.mouseUp(canvas, { ...point, button: 2 });
    const afterRightClick = await currentBuild(client);
    expect(afterRightClick.allocated_nodes).toStrictEqual([1, 2, 3, 4]);

    // Hover shows Allocate diff; clicking immediately clears stale Allocate diff.
    fireEvent.mouseMove(canvas, point);
    const tooltip = await screen.findByRole("tooltip");
    await vi.waitFor(() => {
      expect(tooltip.textContent).toContain("Allocating this node");
    });
    fireEvent.mouseDown(canvas, { ...point, button: 0 });
    fireEvent.mouseUp(canvas, { ...point, button: 0 });
    await vi.waitFor(() => {
      expect(tooltip.textContent).not.toContain("Allocating this node");
    });
    await vi.waitFor(() => {
      expect(tooltip.textContent).toContain("Unallocating this node will give you:");
    });

    // Wheel zoom clears hover tooltip.
    canvas.dispatchEvent(
      new WheelEvent("wheel", { bubbles: true, cancelable: true, deltaY: -100 }),
    );
    await vi.waitFor(() => {
      expect(screen.queryByRole("tooltip")).toBeNull();
    });

    // Reset view, then consecutive mousemove drag events accumulate pan deltas (+120px).
    fireEvent.click(screen.getByRole("button", { name: "Reset view" }));
    fireEvent.mouseDown(canvas, { button: 0, clientX: 200, clientY: 200 });
    fireEvent.mouseMove(canvas, { clientX: 260, clientY: 200 });
    fireEvent.mouseMove(canvas, { clientX: 320, clientY: 200 });
    fireEvent.mouseUp(canvas, { clientX: 320, clientY: 200 });
    const pannedPoint = { button: 0, clientX: point.clientX + 120, clientY: point.clientY };
    fireEvent.mouseDown(canvas, pannedPoint);
    fireEvent.mouseUp(canvas, pannedPoint);
    await vi.waitFor(async () => {
      const afterPanClick = await currentBuild(client);
      // The first click allocated the path 5, 6. The click after the pan unallocates the keystone.
      expect(afterPanClick.allocated_nodes).toStrictEqual([1, 2, 3, 4, 5]);
    });
  });
});
