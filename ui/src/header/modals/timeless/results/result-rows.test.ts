// Weights read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { TimelessSeedMatch, TimelessSeedSearchRequest } from "../../../../backend/types";
import { describe, expect, it } from "vitest";
import { resultLabel, resultTooltip, searchOrder } from "./result-rows";

function filter(id: string): TimelessSeedSearchRequest["filters"][number] {
  return { min_weight: 0, mod_id: id, second_weight: 0, weight: 1 };
}

const REQUEST: TimelessSeedSearchRequest = {
  allocated_only: false,
  conqueror: "Kaom",
  fallback_filters: [filter("b"), filter("c"), filter("hidden")],
  filters: [filter("a"), filter("b")],
  jewel_type: 2,
  node_distance: 0,
  protected_nodes: [],
  socket_node_id: 8,
  unweighted_desired_ids: ["hidden"],
};

function node(id: string, name: string, weight: number): TimelessSeedMatch["matches"][number] {
  return {
    allocated: true,
    is_replacement: true,
    mod_id: id,
    mod_name: id,
    node_id: 1,
    original_name: name,
    stat_lines: [],
    weight,
  };
}

const MATCH: TimelessSeedMatch = {
  matched_count: 3,
  matches: [node("c", "Notable C", 1.255), node("a", "Notable A", 2), node("a", "Notable B", 1)],
  seed: 1234,
  total_score: 4.255,
};

describe("the rows of the results of upstream's finder", () => {
  it("orders the desired passives, then the other fallback passives", () => {
    expect(searchOrder(REQUEST)).toStrictEqual(["a", "b", "c"]);
  });

  it("shows the weight of the first seven passives of the search", () => {
    expect(resultLabel(MATCH, ["a", "b", "c"])).toBe("1234:  3  0  1.25");
    const many = ["a", "b", "c", "d", "e", "f", "g", "h"];
    expect(resultLabel(MATCH, many)).toBe("1234:  3  0  1.25  0  0  0  0  ...");
  });

  it("lists the tree passives of each passive of the seed in the tooltip", () => {
    const mods = [{ id: "a", is_replacement: true, name: "A", stat_lines: ["+1 to A", "+2 to B"] }];
    expect(resultTooltip(MATCH, { heading: ["Heading"], mods, order: ["a", "b", "c"] })).toBe(
      [
        "Heading",
        "Node List:",
        "        +1 to A + +2 to B:",
        "                Notable A",
        "                Notable B",
        "        c:",
        "                Notable C",
        "Combined Node Weight: 4.255",
      ].join("\n"),
    );
  });
});
