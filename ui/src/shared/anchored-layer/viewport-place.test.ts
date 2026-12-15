// Geometry values read clearer as literals.

import { describe, expect, it } from "vitest";
import { placeBelow, placeBeside } from "./viewport-place";

const VIEWPORT = { height: 1000, width: 1600 };

describe("viewport tooltip placement", () => {
  it("places a tooltip to the right of the anchor when it fits", () => {
    const anchor = { bottom: 320, height: 20, left: 600, right: 900, top: 300, width: 300 };
    expect(placeBeside(anchor, { height: 400, width: 320 }, VIEWPORT)).toStrictEqual({
      left: 905,
      top: 300,
    });
  });

  it("shifts a tall tooltip upward so it does not run past the bottom of the window", () => {
    const anchor = { bottom: 320, height: 20, left: 600, right: 900, top: 300, width: 300 };
    expect(placeBeside(anchor, { height: 760, width: 320 }, VIEWPORT)).toStrictEqual({
      left: 905,
      top: 236,
    });
  });

  it("flips to the left of the anchor when the right side overflows the window", () => {
    const anchor = { bottom: 220, height: 20, left: 1200, right: 1500, top: 200, width: 300 };
    expect(placeBeside(anchor, { height: 300, width: 320 }, VIEWPORT)).toStrictEqual({
      left: 875,
      top: 200,
    });
  });

  it("clamps oversized tooltips to the top margin", () => {
    const anchor = { bottom: 520, height: 20, left: 600, right: 900, top: 500, width: 300 };
    expect(placeBeside(anchor, { height: 1200, width: 320 }, VIEWPORT)).toStrictEqual({
      left: 905,
      top: 4,
    });
  });

  it("drops below the anchor when neither side fits without overlapping it", () => {
    const narrow = { height: 1000, width: 1024 };
    const anchor = { bottom: 220, height: 20, left: 250, right: 700, top: 200, width: 450 };
    expect(placeBeside(anchor, { height: 300, width: 360 }, narrow)).toStrictEqual({
      left: 4,
      top: 220,
    });
  });

  it("clamps vertically after dropping below the anchor near the bottom edge", () => {
    const compact = { height: 600, width: 1024 };
    const anchor = { bottom: 470, height: 20, left: 250, right: 700, top: 450, width: 450 };
    expect(placeBeside(anchor, { height: 300, width: 360 }, compact)).toStrictEqual({
      left: 4,
      top: 296,
    });
  });

  it("flips a below-anchored layer above the anchor when the bottom edge overflows", () => {
    const anchor = { bottom: 900, height: 20, left: 400, right: 700, top: 880, width: 300 };
    expect(placeBelow(anchor, { height: 270, width: 300 }, VIEWPORT)).toStrictEqual({
      left: 400,
      top: 610,
    });
  });
});
