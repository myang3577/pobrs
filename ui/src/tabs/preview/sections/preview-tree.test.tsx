// Test fixtures mirror BuildView and TreeGraphView payloads from Rust, including null and numeric
// IDs.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

import type { BuildView, TreeGraphView, TreeNodeKind, TreeNodeView } from "../../../backend/types";
import { buildPreviewPassives, hasAllocatedTree } from "./preview-passives";
import { describe, expect, it } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { PreviewTree } from "./PreviewTree";
import type { ReadOnlyTreeWorkbench } from "../../../workspace/ReadOnlyTree";
import { demoBuild } from "../../../backend/mock-demo";

function makeNode(spec: {
  readonly ascendancy?: boolean;
  readonly ascendancyName?: string | null;
  readonly id: number;
  readonly kind: TreeNodeKind;
  readonly name: string;
}): TreeNodeView {
  return {
    ascendancy: spec.ascendancy ?? false,
    ascendancy_name: spec.ascendancyName ?? null,
    granted_skills: [],
    id: spec.id,
    kind: spec.kind,
    mastery_effects: [],
    name: spec.name,
    stats: [],
    unsupported_lines: [],
    x: spec.id * 40,
    y: 0,
  };
}

function makeTree(nodes: readonly TreeNodeView[]): TreeGraphView {
  return {
    edges: nodes.slice(1).map((node, index) => [nodes[index]?.id ?? node.id, node.id]),
    nodes,
    version: "3_30",
  };
}

function makeWorkbench(tree: TreeGraphView | undefined): ReadOnlyTreeWorkbench {
  return {
    assetManifest: undefined,
    assetRevision: 0,
    tree,
  };
}

function makeBuild(overrides: Partial<BuildView> = {}): BuildView {
  return {
    ...demoBuild("poe1", true),
    ...overrides,
  };
}

const SAMPLE_TREE = makeTree([
  makeNode({ id: 1, kind: "start", name: "Marauder" }),
  makeNode({ id: 2, kind: "normal", name: "Strength" }),
  makeNode({ id: 3, kind: "keystone", name: "Resolute Technique" }),
  makeNode({ id: 4, kind: "keystone", name: "Mind Over Matter" }),
  makeNode({ id: 5, kind: "notable", name: "Born to Fight" }),
  makeNode({ id: 6, kind: "notable", name: "Cruel Preparation" }),
  makeNode({
    ascendancy: true,
    ascendancyName: "Juggernaut",
    id: 7,
    kind: "notable",
    name: "Unstoppable",
  }),
  makeNode({
    ascendancy: true,
    ascendancyName: "Juggernaut",
    id: 8,
    kind: "notable",
    name: "Unbreakable",
  }),
  makeNode({ id: 9, kind: "mastery", name: "Life Mastery" }),
  makeNode({ id: 10, kind: "socket", name: "Jewel Socket" }),
  makeNode({ id: 11, kind: "keystone", name: "Unallocated Keystone" }),
]);

describe(hasAllocatedTree, () => {
  it("returns false for empty or single-node allocations and true for more than one node", () => {
    expect(hasAllocatedTree(makeBuild({ allocated_nodes: [] }))).toBe(false);
    expect(hasAllocatedTree(makeBuild({ allocated_nodes: [1] }))).toBe(false);
    expect(hasAllocatedTree(makeBuild({ allocated_nodes: [1, 1] }))).toBe(false);
    expect(hasAllocatedTree(makeBuild({ allocated_nodes: [1, 2] }))).toBe(true);
  });
});

describe(buildPreviewPassives, () => {
  it("separates allocated keystones, ascendancy notables, and notables and applies timeless, cluster, and override names", () => {
    const build = makeBuild({
      allocated_nodes: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 1001, 1002],
      cluster_graph: {
        edges: [[10, 1001]],
        nodes: [
          makeNode({ id: 1001, kind: "notable", name: "Feed the Fury" }),
          makeNode({ id: 1002, kind: "keystone", name: "Hollow Palm Technique" }),
          makeNode({ id: 1003, kind: "notable", name: "Unallocated Cluster Notable" }),
        ],
      },
      node_overrides: [
        {
          active_effect_image: null,
          icon: null,
          name: "Blood Magic",
          node_id: 3,
          stats: ["Removes all mana"],
        },
      ],
      tree_annotations: {
        anointed_nodes: [],
        class_start_paths: [],
        jewel_radii: [],
        threshold_sockets: [],
        timeless_nodes: [
          {
            display_name: "Corrupted Soul",
            jewel_name: "Glorious Vanity",
            node_id: 4,
            original_name: "Mind Over Matter",
            replaced: true,
            stats: ["50% of Non-Chaos Damage taken bypasses Energy Shield"],
          },
          {
            display_name: "Ritual of Might",
            jewel_name: "Glorious Vanity",
            node_id: 6,
            original_name: "Cruel Preparation",
            replaced: true,
            stats: ["+20% to Fire Resistance"],
          },
        ],
      },
    });

    const lists = buildPreviewPassives(build, SAMPLE_TREE);
    expect(lists.keystones.map((entry) => entry.name)).toStrictEqual([
      "Blood Magic",
      "Corrupted Soul",
      "Hollow Palm Technique",
    ]);
    expect(lists.ascendancyNotables.map((entry) => entry.name)).toStrictEqual([
      "Unbreakable",
      "Unstoppable",
    ]);
    expect(lists.notables.map((entry) => entry.name)).toStrictEqual([
      "Born to Fight",
      "Feed the Fury",
      "Ritual of Might",
    ]);
  });

  it("keeps the tattoo name of a node that an additive Timeless Jewel changes", () => {
    const build = makeBuild({
      allocated_nodes: [1, 5],
      node_overrides: [
        {
          active_effect_image: null,
          icon: null,
          name: "Honoured Tattoo of the Oak",
          node_id: 5,
          stats: ["+30 to Strength"],
        },
      ],
      tree_annotations: {
        anointed_nodes: [],
        class_start_paths: [],
        jewel_radii: [],
        threshold_sockets: [],
        timeless_nodes: [
          {
            display_name: "Born to Fight",
            jewel_name: "Lethal Pride",
            node_id: 5,
            original_name: "Born to Fight",
            replaced: false,
            stats: ["+4% to Critical Strike Multiplier"],
          },
        ],
      },
    });

    const lists = buildPreviewPassives(build, SAMPLE_TREE);
    expect(lists.notables.map((entry) => entry.name)).toStrictEqual(["Honoured Tattoo of the Oak"]);
  });
});

describe(PreviewTree, () => {
  it("hides the tree section when the build has no allocations beyond the start node", () => {
    render(
      <PreviewTree
        build={makeBuild({ allocated_nodes: [1] })}
        workbench={makeWorkbench(SAMPLE_TREE)}
      />,
    );
    expect(screen.queryByRole("region", { name: "Passive Tree" })).toBeNull();
  });

  it("renders keystone, ascendancy notable, and notable lists with the read-only tree canvas", () => {
    const build = makeBuild({
      allocated_nodes: [1, 3, 5, 7, 1001],
      cluster_graph: {
        edges: [],
        nodes: [makeNode({ id: 1001, kind: "notable", name: "Martial Prowess" })],
      },
    });

    render(<PreviewTree build={build} workbench={makeWorkbench(SAMPLE_TREE)} />);
    const section = screen.getByRole("region", { name: "Passive Tree" });

    expect(
      within(within(section).getByRole("list", { name: "Keystones" }))
        .getAllByRole("listitem")
        .map((item) => item.textContent),
    ).toStrictEqual(["Resolute Technique"]);
    expect(
      within(within(section).getByRole("list", { name: "Ascendancy Notables" }))
        .getAllByRole("listitem")
        .map((item) => item.textContent),
    ).toStrictEqual(["Unstoppable"]);
    expect(
      within(within(section).getByRole("list", { name: "Notables" }))
        .getAllByRole("listitem")
        .map((item) => item.textContent),
    ).toStrictEqual(["Born to Fight", "Martial Prowess"]);

    expect(within(section).getByLabelText("Passive tree").tagName).toBe("CANVAS");
  });

  it("omits empty passive lists when only normal nodes are allocated", () => {
    render(
      <PreviewTree
        build={makeBuild({ allocated_nodes: [1, 2] })}
        workbench={makeWorkbench(SAMPLE_TREE)}
      />,
    );
    const section = screen.getByRole("region", { name: "Passive Tree" });
    expect(within(section).queryByRole("list")).toBeNull();
    expect(within(section).getByLabelText("Passive tree").tagName).toBe("CANVAS");
  });

  it("leaves arrow keys and Ctrl+M to the page because the read-only tree has no specs", () => {
    render(
      <PreviewTree
        build={makeBuild({ allocated_nodes: [1, 2] })}
        workbench={makeWorkbench(SAMPLE_TREE)}
      />,
    );
    expect(fireEvent.keyDown(document.body, { key: "ArrowDown" })).toBe(true);
    expect(fireEvent.keyDown(document.body, { key: "ArrowUp" })).toBe(true);
    expect(fireEvent.keyDown(document.body, { ctrlKey: true, key: "m" })).toBe(true);
  });
});
