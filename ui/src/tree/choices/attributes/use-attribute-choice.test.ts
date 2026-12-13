// @vitest-environment jsdom

// Tree nodes outside an ascendancy have a null ascendancy name, as the IPC payload has.
/* oxlint-disable unicorn/no-null */

// Node IDs read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { AllocMode, PassiveAttribute, TreeNodeView } from "../../../backend/types";
import { act, renderHook } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { useAttributeChoice } from "./use-attribute-choice";

const ATTRIBUTE_NODE: TreeNodeView = {
  ascendancy: false,
  ascendancy_name: null,
  choice: { kind: "attribute" },
  granted_skills: [],
  id: 7,
  kind: "normal",
  mastery_effects: [],
  name: "Attribute",
  stats: ["+5 to any Attribute"],
  unsupported_lines: [],
  x: 0,
  y: 0,
};

describe(useAttributeChoice, () => {
  it("allocates the path that the click traced, after the trace ends", () => {
    const onAllocatePath = vi.fn<(nodeIds: readonly number[], mode: AllocMode) => unknown>();
    const onPathAttribute = vi.fn<(attribute: PassiveAttribute) => void>();
    let path: readonly number[] = [5, 6, 7];
    const { result } = renderHook(() =>
      useAttributeChoice({
        allocMode: 0,
        allocated: new Set([1]),
        attributeOptions: [{ attribute: "dexterity", unlocked_by: [] }],
        buildGeneration: 1,
        choices: {
          onNodeAttribute: vi.fn<(nodeId: number, attribute: PassiveAttribute) => void>(),
          onPathAttribute,
          pathAttribute: "strength",
        },
        nodes: [ATTRIBUTE_NODE],
        onAllocatePath,
        onNodeClick: vi.fn<(nodeId: number, mode: AllocMode) => unknown>(),
        pathIn: () => path,
      }),
    );
    act(() => {
      result.current.handleNodeClick(7, 1);
    });
    // The Shift trace ends when the user moves to the picker. The shortest path is shorter.
    path = [7];
    act(() => {
      result.current.handleChoose("dexterity");
    });
    expect(onPathAttribute).toHaveBeenCalledWith("dexterity");
    expect(onAllocatePath).toHaveBeenCalledWith([5, 6, 7], 1);
  });
});
