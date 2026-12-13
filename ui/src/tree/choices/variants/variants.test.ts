// @vitest-environment jsdom

// Tree nodes outside an ascendancy have a null ascendancy name, as the IPC payload has.
/* oxlint-disable unicorn/no-null */

// Node IDs and effect IDs read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type {
  NodeOverrideView,
  NodeVariantInput,
  TreeGraphView,
  TreeNodeView,
} from "../../../backend/types";
import { act, renderHook } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { nextAttribute, unlockedAttributes } from "../attributes/attribute-labels";
import { useNodePath } from "../../path/use-tree-path";
import { useVariantChoice } from "./use-variant-choice";
import { variantLabels } from "./variant-labels";
import { withVisibleVariants } from "./variant-visibility";

function node(id: number, extra: Partial<TreeNodeView>): TreeNodeView {
  return {
    ascendancy: true,
    ascendancy_name: "Master at Arms",
    granted_skills: [],
    id,
    kind: "notable",
    mastery_effects: [],
    name: `Node ${id}`,
    stats: [],
    unsupported_lines: [],
    x: id * 100,
    y: 0,
    ...extra,
  };
}

const VARIANT_NODE = node(10, {
  choice: {
    kind: "variant",
    variants: [
      { effect_id: 101, name: "Redblade", stats: [] },
      { effect_id: 102, name: "Brinerot", stats: [] },
    ],
  },
});

/** Start 1 - variant node 10 - 11 (needs 101), 12 (needs 102), and the preview 14. */
const TREE: TreeGraphView = {
  edges: [
    [1, 10],
    [10, 11],
    [10, 12],
    [10, 14],
  ],
  nodes: [
    node(1, { kind: "start" }),
    VARIANT_NODE,
    node(11, { variant_requirement: { effect_id: 101, node_id: 10 } }),
    node(12, { variant_requirement: { effect_id: 102, node_id: 10 } }),
    node(14, { variant_requirement: { effect_id: null, node_id: 10 } }),
  ],
  version: "1_0",
};

function chose(effect: number): readonly NodeOverrideView[] {
  return [
    {
      active_effect_image: null,
      icon: null,
      name: "Variant",
      node_id: 10,
      stats: [],
      variant_effect_id: effect,
    },
  ];
}

function shown(allocated: readonly number[], overrides?: readonly NodeOverrideView[]): number[] {
  return withVisibleVariants(TREE, allocated, overrides).nodes.map((entry) => entry.id);
}

function ignore(): void {
  // The test does not allocate.
}

function renderChoice(
  allocated: readonly number[],
  onChoose: (input: NodeVariantInput) => void,
): ReturnType<typeof renderHook<ReturnType<typeof useVariantChoice>, unknown>> {
  return renderHook(() =>
    useVariantChoice({
      allocated: new Set(allocated),
      buildGeneration: 1,
      choices: { chosen: { 10: 102 }, onChoose },
      nodes: TREE.nodes,
      pathIn: (nodeId) => [nodeId],
    }),
  );
}

describe("multiple-choice variant nodes", () => {
  it("show the previews while their node has no variant", () => {
    expect(shown([1])).toStrictEqual([1, 10, 14]);
    expect(shown([1, 10])).toStrictEqual([1, 10, 14]);
    // A variant counts only while its node is allocated.
    expect(shown([1], chose(102))).toStrictEqual([1, 10, 14]);
  });

  it("show the passives of the chosen variant and their edges", () => {
    expect(shown([1, 10], chose(102))).toStrictEqual([1, 10, 12]);
    expect(shown([1, 10], chose(101))).toStrictEqual([1, 10, 11]);
    expect(withVisibleVariants(TREE, [1, 10], chose(102)).edges).toStrictEqual([
      [1, 10],
      [10, 12],
    ]);
  });

  it("cannot allocate a preview", () => {
    const { result } = renderHook(() =>
      useNodePath({
        allocMode: 0,
        allocated: [1, 10],
        onAllocatePath: undefined,
        onToggleNode: ignore,
        tree: withVisibleVariants(TREE, [1, 10]),
      }),
    );
    expect(result.current.pathTo(14)).toBeUndefined();
    expect(result.current.pathTo(10)).toStrictEqual([]);
  });

  it("open the variants on a left click that allocates the node", () => {
    const onChoose = vi.fn<(input: NodeVariantInput) => void>();
    const { result } = renderChoice([1], onChoose);
    expect(result.current.handleNodeClick(11, 0)).toBe(false);
    act(() => {
      result.current.handleNodeClick(10, 1);
    });
    expect(result.current.target?.node.id).toBe(10);
    act(() => {
      result.current.handleChoose(101);
    });
    expect(onChoose).toHaveBeenCalledWith({ effectId: 101, mode: 1, nodeId: 10, path: [10] });
    expect(result.current.target).toBeUndefined();
  });

  it("open the variants of an allocated node on a right click", () => {
    const { result } = renderChoice([1, 10], vi.fn<(input: NodeVariantInput) => void>());
    expect(result.current.handleNodeClick(10, 0)).toBe(false);
    act(() => {
      result.current.handleNodeContextMenu(VARIANT_NODE);
    });
    expect(result.current.target?.chosen).toBe(102);
  });

  it("label variants with the same name by their stats", () => {
    expect(
      variantLabels([
        { effect_id: 1, name: "Target", stats: ["Runic Ward", "No Reservation"] },
        { effect_id: 2, name: "Target", stats: ["Leylines"] },
        { effect_id: 3, name: "Heist", stats: ["Other"] },
      ]),
    ).toStrictEqual(["Target: Runic Ward; No Reservation", "Target: Leylines", "Heist"]);
  });
});

describe("attribute options", () => {
  const options: TreeGraphView["attribute_options"] = [
    { attribute: "strength", unlocked_by: [] },
    { attribute: "dexterity", unlocked_by: [] },
    { attribute: "intelligence", unlocked_by: [] },
    { attribute: "damage", unlocked_by: [46_454] },
    { attribute: "cost_efficiency", unlocked_by: [46_454] },
  ];

  it("need one of their unlocking nodes", () => {
    expect(unlockedAttributes(options, new Set([1]))).toStrictEqual([
      "strength",
      "dexterity",
      "intelligence",
    ]);
    expect(unlockedAttributes(options, new Set([46_454]))).toHaveLength(5);
  });

  it("switch to the next unlocked option, and after the last to the first", () => {
    const all = unlockedAttributes(options, new Set([46_454]));
    expect(nextAttribute(all, "Intelligence")).toBe("damage");
    expect(nextAttribute(all, "Cost Efficiency")).toBe("strength");
    const basic = unlockedAttributes(options, new Set());
    expect(nextAttribute(basic, "Intelligence")).toBe("strength");
    expect(nextAttribute(basic, "Attribute")).toBeUndefined();
  });
});
