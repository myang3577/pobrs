// Weights read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import {
  ascendancyOutcome,
  rowOf,
  rowWeights,
  withAddedRow,
  withAscendancyOutcome,
  withNodeWeights,
} from "./search-rows";
import { describe, expect, it } from "vitest";

const WEIGHTS = { minimum: 12.4, primary: 1.23456, secondary: 0 };

describe("the rows that the sliders of upstream's finder write", () => {
  it("adds a row with the weights of the slider labels", () => {
    expect(withAddedRow("", "a", WEIGHTS)).toBe("a, 1.235, 0, 12");
    expect(withAddedRow("b, 1", "a", { ...WEIGHTS, minimum: 500 })).toBe(
      "b, 1\na, 1.235, 0, required",
    );
  });

  it("writes the weights of the rows of a passive and each row with `, `", () => {
    expect(withNodeWeights("a 1\n\nb,2,3,4,extra\nb", "b", WEIGHTS)).toBe(
      "a, 1\nb, 1.235, 0, 12, extra\nb, 1.235, 0, 12",
    );
  });

  it("reads the weights of a row as `updateSliders`", () => {
    expect(rowOf("a, 1\nb, 20, -1, required", "b")).toStrictEqual(["b", "20", "-1", "required"]);
    expect(rowWeights(["b", "20", "-1", "required"])).toStrictEqual({
      minimum: 500,
      primary: 10,
      secondary: 0,
    });
    expect(rowWeights(["b", "required", "x", "800"], 0)).toStrictEqual({
      minimum: 500,
      primary: 10,
      secondary: 0,
    });
  });

  it("keeps one Reclaimed Malevolence outcome in the desired list", () => {
    const outcome = "abyss_special_ascendancy_notable_3";
    const text = withAscendancyOutcome("x, 1\nabyss_special_ascendancy_notable_1, 1", outcome);
    expect(text).toBe(`x, 1\n${outcome}, 1, 0, 1`);
    expect(ascendancyOutcome(text)).toBe(outcome);
    expect(withAscendancyOutcome(text)).toBe("x, 1");
    expect(ascendancyOutcome("x, 1")).toBeUndefined();
  });
});
