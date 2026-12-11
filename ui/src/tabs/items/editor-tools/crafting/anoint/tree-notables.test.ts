// Test data uses the same nullable fields as the tree response.
/* oxlint-disable unicorn/no-null */
import { describe, expect, it } from "vitest";
import { treeNotablesOf } from "./tree-notables";

describe(treeNotablesOf, () => {
  it("filters tree notables to non-ascendancy notables sorted by name", () => {
    const notables = treeNotablesOf({
      edges: [],
      nodes: [
        {
          ascendancy: false,
          ascendancy_name: null,
          id: 1,
          kind: "notable",
          mastery_effects: [],
          name: "Zephyr",
          stats: ["+10 to Dexterity"],
          x: 0,
          y: 0,
        },
        {
          ascendancy: true,
          ascendancy_name: "Juggernaut",
          id: 2,
          kind: "notable",
          mastery_effects: [],
          name: "Unstoppable",
          stats: [],
          x: 0,
          y: 0,
        },
        {
          ascendancy: false,
          ascendancy_name: null,
          id: 3,
          kind: "keystone",
          mastery_effects: [],
          name: "Resolute Technique",
          stats: [],
          x: 0,
          y: 0,
        },
        {
          ascendancy: false,
          ascendancy_name: null,
          id: 4,
          kind: "notable",
          mastery_effects: [],
          name: "Beef",
          stats: ["+30 to Strength"],
          x: 0,
          y: 0,
        },
      ],
      version: "3_30",
    });
    expect(notables.map((node) => node.name)).toStrictEqual(["Beef", "Zephyr"]);
  });

  it("prefers notables with oil/emotion recipes when the tree exposes recipe metadata", () => {
    const notables = treeNotablesOf({
      edges: [],
      nodes: [
        {
          ascendancy: false,
          ascendancy_name: null,
          id: 1,
          kind: "notable",
          mastery_effects: [],
          name: "Anointable Notable",
          recipe: ["ClearOil", "ClearOil", "ClearOil"],
          stats: ["+10 to Strength"],
          x: 0,
          y: 0,
        },
        {
          ascendancy: false,
          ascendancy_name: null,
          id: 2,
          kind: "notable",
          mastery_effects: [],
          name: "Cluster Only Notable",
          recipe: [],
          stats: ["+20 to Strength"],
          x: 0,
          y: 0,
        },
      ],
      version: "3_30",
    });
    expect(notables.map((node) => node.name)).toStrictEqual(["Anointable Notable"]);
  });
});
