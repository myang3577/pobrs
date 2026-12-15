// Levels and point counts read clearer as literals.
/* oxlint-disable unicorn/no-null */

import { describe, expect, it } from "vitest";
import { progressText } from "./point-progress";

describe(progressText, () => {
  it("writes the PoE 1 point tooltip of upstream Build:EstimatePlayerProgress", () => {
    expect(
      progressText(
        {
          act: 6,
          extra_points: 1,
          labyrinth: "Cruel Lab",
          quest_points: 9,
          required_level: 50,
        },
        "poe1",
      ),
    ).toBe(
      "Required Level: 50\nEstimated Progress:\nAct: 6\nQuestpoints: 9\nExtra Skillpoints: 1\nLabyrinth: Cruel Lab",
    );
  });

  it("writes Act N and Endgame and leaves out quest points for PoE 2", () => {
    expect(
      progressText(
        {
          act: 2,
          extra_points: 0,
          labyrinth: null,
          quest_points: null,
          required_level: 20,
        },
        "poe2",
      ),
    ).toBe("Required Level: 20\nEstimated Progress:\nAct: Act 2\nExtra Skillpoints: 0");

    expect(
      progressText(
        {
          act: null,
          extra_points: 0,
          labyrinth: null,
          quest_points: null,
          required_level: 100,
        },
        "poe2",
      ),
    ).toBe("Required Level: 100\nEstimated Progress:\nAct: Endgame\nExtra Skillpoints: 0");
  });
});
