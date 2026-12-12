import { describe, expect, it } from "vitest";
import { treeNodeView } from "../../../../../testing/fixtures/tree-node";
import { treeNotablesOf } from "./tree-notables";

describe(treeNotablesOf, () => {
  it("filters tree notables to non-ascendancy notables sorted by name", () => {
    const notables = treeNotablesOf({
      edges: [],
      nodes: [
        treeNodeView({ id: 1, kind: "notable", name: "Zephyr", stats: ["+10 to Dexterity"] }),
        treeNodeView({
          ascendancy: true,
          ascendancy_name: "Juggernaut",
          id: 2,
          kind: "notable",
          name: "Unstoppable",
        }),
        treeNodeView({ id: 3, kind: "keystone", name: "Resolute Technique" }),
        treeNodeView({ id: 4, kind: "notable", name: "Beef", stats: ["+30 to Strength"] }),
      ],
      version: "3_30",
    });
    expect(notables.map((node) => node.name)).toStrictEqual(["Beef", "Zephyr"]);
  });

  it("prefers notables with oil/emotion recipes when the tree exposes recipe metadata", () => {
    const notables = treeNotablesOf({
      edges: [],
      nodes: [
        treeNodeView({
          id: 1,
          kind: "notable",
          name: "Anointable Notable",
          recipe: ["ClearOil", "ClearOil", "ClearOil"],
          stats: ["+10 to Strength"],
        }),
        treeNodeView({
          id: 2,
          kind: "notable",
          name: "Cluster Only Notable",
          recipe: [],
          stats: ["+20 to Strength"],
        }),
      ],
      version: "3_30",
    });
    expect(notables.map((node) => node.name)).toStrictEqual(["Anointable Notable"]);
  });
});
