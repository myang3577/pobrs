// Expected screen points are upstream values.
/* oxlint-disable eslint/no-magic-numbers */

import { RADIUS_PICTURE_HEIGHT, RADIUS_PICTURE_WIDTH, worldToScreen } from "./radius-projection";
import { describe, expect, it } from "vitest";

describe(worldToScreen, () => {
  // Values of upstream's `main:WorldToScreen(x, y, 0, 480, 270)`.
  it("projects the ground like upstream's camera", () => {
    expect(worldToScreen(0, 0)).toStrictEqual([240, 120]);
    expect(worldToScreen(0, 30)).toStrictEqual([186, 77]);
    expect([RADIUS_PICTURE_WIDTH, RADIUS_PICTURE_HEIGHT]).toStrictEqual([480, 270]);
  });
});
