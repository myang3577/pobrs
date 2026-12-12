// Node IDs read clearer as literals. Null values mirror Rust Option<String> IPC parameters.
/* oxlint-disable unicorn/no-null */

import { describe, expect, it, vi } from "vitest";
import type { ClassChoices } from "./class-click";
import type { TreeGraphView } from "../../backend/types";
import { selectClassOf } from "./class-click";

const WITCH_START = {
  ascendancy: false,
  ascendancy_name: null,
  choice: { class_name: "Witch", kind: "class" },
  granted_skills: [],
  id: 20,
  kind: "start",
  mastery_effects: [],
  name: "WITCH",
  stats: [],
  threshold_attributes: [],
  unsupported_lines: [],
  x: 0,
  y: 0,
} as const;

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
});
