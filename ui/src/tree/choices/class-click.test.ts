// Node IDs read clearer as literals. Null values mirror Rust Option<String> IPC parameters.
/* oxlint-disable unicorn/no-null */

import type { TreeGraphView, TreeNodeView } from "../../backend/types";
import { describe, expect, it, vi } from "vitest";
import type { ClassChoices } from "./class-click";
import { selectClassOf } from "./class-click";

const TREE_NODE = {
  ascendancy: false,
  ascendancy_name: null,
  granted_skills: [],
  id: 20,
  kind: "start",
  mastery_effects: [],
  name: "WITCH",
  stats: [],
  unsupported_lines: [],
  x: 0,
  y: 0,
} as const;

const WITCH_START = { ...TREE_NODE, choice: { class_name: "Witch", kind: "class" } } as const;

const TREE: TreeGraphView = { edges: [], nodes: [WITCH_START], version: "3_30" };

function choicesOf(className: string): ClassChoices {
  return {
    ascendancyName: "Juggernaut",
    className,
    onChangeClass: vi.fn<ClassChoices["onChangeClass"]>(),
    onSelectBloodline: vi.fn<ClassChoices["onSelectBloodline"]>(),
    secondaryAscendancy: 0,
  };
}

describe(selectClassOf, () => {
  it("selects the class of a class start", () => {
    const choices = choicesOf("Marauder");
    expect(selectClassOf(WITCH_START, TREE, choices)).toBe(true);
    expect(choices.onChangeClass).toHaveBeenCalledExactlyOnceWith({
      ascendancyName: null,
      className: "Witch",
      nodeId: null,
    });
  });

  it("leaves the class of the build", () => {
    const choices = choicesOf("Witch");
    expect(selectClassOf(WITCH_START, TREE, choices)).toBe(false);
    expect(choices.onChangeClass).not.toHaveBeenCalled();
  });

  it("keeps an ascendancy that uses the nodes of another one", () => {
    const lichNode: TreeNodeView = {
      ...TREE_NODE,
      ascendancy: true,
      ascendancy_name: "Lich",
      id: 21,
      kind: "notable",
    };
    const tree: TreeGraphView = {
      ascendancies: [
        { class_name: "Witch", kind: "class", name: "Lich", node_name: "Lich" },
        { class_name: "Witch", kind: "class", name: "Abyssal Lich", node_name: "Lich" },
      ],
      edges: [],
      nodes: [lichNode],
      version: "1_0",
    };
    const choices = { ...choicesOf("Witch"), ascendancyName: "Abyssal Lich" };
    expect(selectClassOf(lichNode, tree, choices)).toBe(false);
    expect(choices.onChangeClass).not.toHaveBeenCalled();
  });

  it("changes the ascendancy of a preview node without the node", () => {
    const preview: TreeNodeView = {
      ...TREE_NODE,
      ascendancy: true,
      ascendancy_name: "Master at Arms",
      id: 65_349,
      kind: "notable",
      variant_requirement: { effect_id: null, node_id: 635 },
    };
    const tree: TreeGraphView = {
      ascendancies: [
        {
          class_name: "Duelist",
          kind: "class",
          name: "Master at Arms",
          node_name: "Master at Arms",
        },
      ],
      edges: [],
      nodes: [preview],
      version: "1_0",
    };
    const choices = choicesOf("Duelist");
    expect(selectClassOf(preview, tree, choices)).toBe(true);
    expect(choices.onChangeClass).toHaveBeenCalledExactlyOnceWith({
      ascendancyName: "Master at Arms",
      className: "Duelist",
      nodeId: null,
    });
  });
});
