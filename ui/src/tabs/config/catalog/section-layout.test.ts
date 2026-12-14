// Sizes in pixels read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { describe, expect, it } from "vitest";
import { sectionPositions } from "./section-layout";

const THREE_COLUMNS = 1100;

describe(sectionPositions, () => {
  it("puts each section in its column while it fits", () => {
    const sections = [
      { column: 1, height: 200 },
      { column: 2, height: 300 },
      { column: 1, height: 100 },
      { column: 3, height: 50 },
    ];
    expect(sectionPositions(sections, THREE_COLUMNS, 1000)).toStrictEqual([
      { column: 1, offset: 0 },
      { column: 2, offset: 0 },
      { column: 1, offset: 218 },
      { column: 3, offset: 0 },
    ]);
  });

  it("moves a section to the shortest column when its column is full or absent", () => {
    const sections = [
      { column: 1, height: 500 },
      { column: 1, height: 400 },
      { column: 3, height: 100 },
    ];
    expect(sectionPositions(sections, 740, 800)).toStrictEqual([
      { column: 1, offset: 0 },
      { column: 2, offset: 0 },
      { column: 2, offset: 418 },
    ]);
  });
});
