// Tauri payloads use null for Option::None. Line indexes and node IDs read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

import { describe, expect, it } from "vitest";
import { parseTreeNodeView } from "./node";

const COMMAND = "get_tree_viewport_data";

const SOCKET = {
  ascendancy: false,
  ascendancy_name: null,
  granted_skills: [{ level: 20, skill_id: "SummonRagingSpirit" }],
  id: 7,
  kind: "socket",
  mastery_effects: [{ id: 101, stats: ["Odd line"], unsupported_lines: [0] }],
  name: "Jewel Socket",
  stats: ["+10 to Strength", "Odd line"],
  unsupported_lines: [1],
  x: 0,
  y: 0,
};

describe(parseTreeNodeView, () => {
  it("reads the unsupported lines and granted skills", () => {
    expect(parseTreeNodeView(SOCKET, COMMAND, 0)).toStrictEqual(SOCKET);
  });

  it("rejects a granted skill without a level", () => {
    expect(() =>
      parseTreeNodeView({ ...SOCKET, granted_skills: [{ skill_id: "Arc" }] }, COMMAND, 0),
    ).toThrow("level");
    expect(() => parseTreeNodeView({ ...SOCKET, unsupported_lines: ["1"] }, COMMAND, 0)).toThrow(
      "unsupported_lines",
    );
  });

  it("reads the variants of a node and the variant that a node needs", () => {
    const variants = [{ effect_id: 19_007, name: "Redblade", stats: ["Grants Skill: Forge"] }];
    const choice = { ...SOCKET, choice: { kind: "variant", variants } };
    expect(parseTreeNodeView(choice, COMMAND, 0)).toStrictEqual(choice);
    const needs = { ...SOCKET, variant_requirement: { effect_id: null, node_id: 635 } };
    expect(parseTreeNodeView(needs, COMMAND, 0)).toStrictEqual(needs);
    expect(() =>
      parseTreeNodeView({ ...SOCKET, variant_requirement: { effect_id: 1 } }, COMMAND, 0),
    ).toThrow("node_id");
  });

  it("reads the frame art of a PoE 2 node", () => {
    const node_overlay = {
      alloc: "OracleFrameAllocated",
      path: "OracleFrameCanAllocate",
      unalloc: "OracleFrameUnallocated",
    };
    const oracle = { ...SOCKET, node_overlay };
    expect(parseTreeNodeView(oracle, COMMAND, 0)).toStrictEqual(oracle);
    expect(() =>
      parseTreeNodeView({ ...SOCKET, node_overlay: { alloc: "A", path: "P" } }, COMMAND, 0),
    ).toThrow("unalloc");
  });

  it("reads the class that a PoE 1 class start offers", () => {
    const start = { ...SOCKET, choice: { class_name: "Shadow", kind: "class" }, kind: "start" };
    expect(parseTreeNodeView(start, COMMAND, 0)).toStrictEqual(start);
    expect(() => parseTreeNodeView({ ...start, choice: { kind: "class" } }, COMMAND, 0)).toThrow(
      "class_name",
    );
  });
});
