// @vitest-environment jsdom

// Tree nodes outside an ascendancy have a null ascendancy name, as the IPC payload has.
/* oxlint-disable eslint/max-lines, unicorn/no-null */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { COLORS, drawTree } from "../draw/scene/tree-draw";
import type { TreeGraphView, TreeNodeView } from "../../backend/types";
import { act, renderHook } from "@testing-library/react";
import { centerOn, project } from "../tree-geometry";
import { describe, expect, it } from "vitest";
import { findMatchingNodes } from "./tree-search";
import { installFakeCanvas } from "../../testing/fake-canvas";
import { useTreeSearch } from "./use-tree-search";

function node(id: number, name: string, stats: string[]): TreeNodeView {
  return {
    ascendancy: false,
    ascendancy_name: null,
    granted_skills: [],
    id,
    kind: "normal",
    mastery_effects: [],
    name,
    stats,
    unsupported_lines: [],
    x: id * 100,
    y: id * 50,
  };
}

const WALKER = node(2, "Fire Walker", ["30% increased Fire Damage"]);
const NODES = [
  node(1, "Heart of Oak", ["+10% to maximum Life", "Regenerate 1% of Life per second"]),
  WALKER,
  node(3, "Iron Reflexes", ["Converts all Evasion Rating to Armour"]),
];

function ids(query: string): number[] {
  return findMatchingNodes(NODES, query).map((match) => match.id);
}

describe("tree node search", () => {
  it("reads quoted phrases as text, also with pattern characters", () => {
    // Upstream `PassiveTreeView.lua` reads quoted phrases as plain text.
    const bracketed = node(4, "Bracketed", ["[Life] 10% increased Attack Speed"]);
    const matches = findMatchingNodes([...NODES, bracketed], 'Life "[" "10%" "Attack Speed"');
    expect(matches.map((match) => match.id)).toStrictEqual([4]);
  });

  it("matches names and stat lines without regard to case", () => {
    expect(ids("HEART")).toStrictEqual([1]);
    expect(ids("fire damage")).toStrictEqual([2]);
    expect(ids("evasion rating")).toStrictEqual([3]);
  });

  it("needs every word of one alternative, and any of the comma-separated alternatives", () => {
    expect(ids("life regenerate")).toStrictEqual([1]);
    expect(ids("fire armour")).toStrictEqual([]);
    expect(ids("walker, reflexes")).toStrictEqual([2, 3]);
    expect(ids("walker,, ")).toStrictEqual([2]);
  });

  it("matches nothing for a blank query", () => {
    expect(ids("")).toStrictEqual([]);
    expect(ids("  , ")).toStrictEqual([]);
  });

  it("steps forward and back through the matches and wraps around", () => {
    const selected: number[] = [];
    const { result } = renderHook(() =>
      useTreeSearch(NODES, {
        onSelect: (match) => {
          selected.push(match.id);
        },
      }),
    );
    act(() => {
      result.current.handleQuery("e");
    });
    for (const step of ["handlePrev", "handleNext", "handlePrev"] as const) {
      act(() => {
        result.current[step]();
      });
    }

    expect(selected).toStrictEqual([3, 1, 3]);
    expect(result.current.currentId).toBe(3);
  });

  it("centers the view on a node and keeps the zoom", () => {
    const view = { offsetX: 7, offsetY: -3, scale: 0.5 };
    const centered = centerOn(view, WALKER, { height: 600, width: 800 });
    expect(centered.scale).toBe(0.5);
    expect(project(centered, WALKER)).toStrictEqual({ x: 400, y: 300 });
  });

  it("draws a ring of at least 7 px around each match when zoomed out", () => {
    const canvas = installFakeCanvas();
    const graph: TreeGraphView = { edges: [], nodes: NODES, version: "t" };
    drawTree(canvas.context, {
      allocated: new Set(),
      clusterSockets: new Set(),
      currentMatchId: 2,
      game: "poe1",
      graph,
      hoverId: undefined,
      jewelRadii: new Map(),
      matches: new Set([1, 2]),
      nodeById: new Map(NODES.map((item) => [item.id, item])),
      path: new Set(),
      pathStart: undefined,
      size: { height: 600, width: 800 },
      view: { offsetX: 0, offsetY: 0, scale: 0.01 },
    });
    const amber = canvas.rings.filter((ring) => ring.color === COLORS.match);
    expect(amber.map((ring) => [ring.x, ring.y])).toStrictEqual([
      [1, 0.5],
      [2, 1],
    ]);
    expect(amber.every((ring) => ring.radius >= 7)).toBe(true);
    const current = canvas.rings.filter((ring) => ring.color === COLORS.matchCurrent);
    expect(current).toHaveLength(1);
    expect(current[0]?.x).toBe(2);
  });
});

const TYPED = [
  { ...node(1, "Small", []), kind: "normal" },
  { ...node(2, "Notable", []), kind: "notable" },
  { ...node(3, "Keystone", []), kind: "keystone" },
  { ...node(4, "Mastery", []), kind: "mastery" },
  { ...node(5, "Socket", []), kind: "socket" },
  { ...node(65_537, "Cluster", []), kind: "notable" },
  { ...node(6, "is:odd", []), kind: "start" },
  {
    ...node(7, "Life Mastery", []),
    granted_skills: [],
    kind: "mastery",
    mastery_effects: [
      { id: 1, stats: ["Regenerate 2% of Life per second while moving"], unsupported_lines: [] },
    ],
    unsupported_lines: [],
  },
] as const satisfies readonly TreeNodeView[];

const TIMELESS = new Map([
  [
    3,
    {
      display_name: "Ritual of Might",
      jewel_name: "Lethal Pride",
      node_id: 3,
      original_name: "Iron Reflexes",
      replaced: true,
      stats: ["+20 to Strength"],
    },
  ],
  [
    1,
    {
      display_name: "Heart of Oak",
      jewel_name: "Militant Faith",
      node_id: 1,
      original_name: "Heart of Oak",
      replaced: false,
      stats: ["+5 to Dexterity"],
    },
  ],
]);

function typedIds(query: string): number[] {
  return findMatchingNodes(TYPED, query).map((match) => match.id);
}

function contextIds(query: string): number[] {
  const context = { allocated: new Set([1, 3]), timeless: TIMELESS };
  return findMatchingNodes(NODES, query, context).map((match) => match.id);
}

describe("structured tree node search", () => {
  it.each([
    ["-fire", [1, 3]],
    ["!fire -life", [3]],
    ["damage -walker, armour", [3]],
    ["-", []],
    [String.raw`/^\d+% increased/`, [2]],
    ["/heart|iron/", [1, 3]],
    ["/of oak/", [1]],
    ["-/life/", [2, 3]],
    ["/[/", []],
    ["name:fire", [2]],
    ["stat:walker", []],
    ["stat:/^converts/", [3]],
    ["NAME:heart -stat:armour", [1]],
    ["name: fire", [2]],
    ["/heart/i", [1]],
    ["/HEART/gi, /walker/m", [1, 2]],
    ["name:/fire/i", [2]],
    ["-/life/i", [2, 3]],
    ["/heart/k", []],
    [String.raw`/\d+\%/`, [1, 2]],
    [`/${"o".repeat(129)}/`, []],
  ])("matches %j by negation, regex, and field", (query, expected) => {
    expect(ids(query)).toStrictEqual(expected);
  });

  it("matches an invalid regex or a word with text after its closing slash as text", () => {
    const odd = [node(4, "Odd [ Name", []), node(5, "Path /a/b", []), node(6, "Path a", [])];
    expect(findMatchingNodes(odd, "/[/").map((match) => match.id)).toStrictEqual([4]);
    expect(findMatchingNodes(odd, "/a/b").map((match) => match.id)).toStrictEqual([5]);
  });

  it("handles uppercase M and S regex flags identically to lowercase", () => {
    const multiline = [node(1, "Alpha\nBeta", [])];
    const queries = [
      "/^beta/",
      "/^beta/m",
      "/^beta/M",
      "/alpha.beta/",
      "/alpha.beta/s",
      "/alpha.beta/S",
    ];
    expect(
      queries.map((query) => findMatchingNodes(multiline, query).map((match) => match.id)),
    ).toStrictEqual([[], [1], [1], [], [1], [1]]);
  });

  it("rejects nested-quantifier regexes as literal text while keeping safe repeated groups", () => {
    const sample = [
      node(1, "Repeated", ["+20 to maximum life and +15% to fire!"]),
      node(2, "Literal (a+)+", []),
      node(3, "FireFire", []),
    ];
    const queries = [
      "/([a-z ]+)+$/",
      "/(a+)+/",
      "/(a*)+/",
      "/(a+){2,}/",
      "/((a+))+/",
      "/(?:fire)+/",
      "/(fire){2}/",
    ];
    expect(
      queries.map((query) => findMatchingNodes(sample, query).map((match) => match.id)),
    ).toStrictEqual([[], [2], [], [], [], [1, 3], [3]]);
  });

  it("matches mounted cluster child sockets with static tree IDs as cluster nodes", () => {
    const sockets = [
      { ...node(10_532, "Socket", []), kind: "socket" },
      { ...node(5, "Socket", []), kind: "socket" },
    ] as const satisfies readonly TreeNodeView[];
    const context = { clusterSockets: new Set([10_532]) };
    const found = findMatchingNodes(sockets, "is:cluster is:socket", context);
    expect(found.map((match) => match.id)).toStrictEqual([10_532]);
    expect(findMatchingNodes(sockets, "is:cluster")).toStrictEqual([]);
  });

  it.each([
    ["is:small", [1]],
    ["is:NOTABLE", [2, 65_537]],
    ["is:keystone, is:mastery", [3, 4, 7]],
    ["is:socket", [5]],
    ["is:cluster", [65_537]],
    ["is:notable -is:cluster", [2]],
    ["is:odd", [6]],
    ["while moving", [7]],
  ])("matches %j by node type, unknown flag text, or mastery effect", (query, expected) => {
    expect(typedIds(query)).toStrictEqual(expected);
  });

  it.each([
    ["is:allocated", [1, 3]],
    ["is:unallocated", [2]],
    ["!is:allocated fire", [2]],
    ["stat:strength", [3]],
    ["name:ritual", [3]],
    ["name:reflexes", [3]],
    ["evasion", []],
    ["stat:dexterity", [1]],
    ["stat:dexterity stat:maximum", [1]],
  ])("matches %j by allocation state and timeless jewel changes", (query, expected) => {
    expect(contextIds(query)).toStrictEqual(expected);
  });

  it("needs a context for allocation state and timeless jewel changes", () => {
    expect(ids("is:allocated")).toStrictEqual([]);
    expect(ids("strength")).toStrictEqual([]);
  });

  it("matches exact double-quoted phrases and negated quoted phrases", () => {
    const sample = [
      node(1, "Heart of Oak", ["+10% to maximum Life", "Regenerate 1% of Life per second"]),
      node(2, "Split Words", ["+10% to maximum Armour", "+20 to Life"]),
      node(3, "Fire Walker", ["30% increased Fire Damage"]),
    ];
    function matchIds(query: string): number[] {
      return findMatchingNodes(sample, query).map((match) => match.id);
    }
    expect(matchIds('"maximum life"')).toStrictEqual([1]);
    expect(matchIds('-"maximum life" life')).toStrictEqual([2]);
    expect(matchIds('name:"heart of oak", stat:"fire damage"')).toStrictEqual([1, 3]);
    expect(matchIds('""')).toStrictEqual([]);
  });

  it("matches oil:, emotion:, and distilled: anoint and instill recipes", () => {
    const anointed: readonly TreeNodeView[] = [
      { ...node(1, "Whispers of Doom", []), kind: "notable", recipe: ["GoldenOil", "GoldenOil"] },
      { ...node(2, "Beef", []), kind: "notable", recipe: ["SepiaOil", "AmberOil", "AmberOil"] },
      {
        ...node(3, "Honed Instincts", []),
        kind: "notable",
        recipe: ["Paranoia", "DistilledGreed"],
      },
      node(4, "Travel", []),
    ];
    function matchIds(query: string): number[] {
      return findMatchingNodes(anointed, query).map((match) => match.id);
    }
    expect(matchIds("oil:golden")).toStrictEqual([1]);
    expect(matchIds('oil:"golden oil"')).toStrictEqual([1]);
    expect(matchIds("oil:sepia oil:amber")).toStrictEqual([2]);
    expect(matchIds("emotion:paranoia distilled:greed")).toStrictEqual([3]);
    expect(matchIds("-oil:golden is:notable")).toStrictEqual([2, 3]);
  });
});
