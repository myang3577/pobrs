// Test fixtures use numeric coordinates and JSON null payloads.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

import type { TreeClassBackgroundView, TreeGroupBackgroundView } from "../../types";
import { describe, expect, it } from "vitest";
import { parseOptionalTreeGraphView } from ".";

const COMMAND = "get_tree_viewport_data";

const BASE_NODE = {
  ascendancy: false,
  id: 1,
  kind: "mastery",
  mastery_effects: [],
  name: "Life Mastery",
  stats: [],
  x: 100,
  y: 200,
};

describe(parseOptionalTreeGraphView, () => {
  it("stays backward-compatible when visual metadata fields are omitted", () => {
    const graph = parseOptionalTreeGraphView(
      {
        edges: [],
        nodes: [BASE_NODE],
        version: "3_30",
      },
      COMMAND,
    );
    expect(graph).toStrictEqual({
      arcs: [],
      edges: [],
      nodes: [{ ...BASE_NODE, ascendancy_name: null }],
      version: "3_30",
    });
  });

  it("validates optional node icons and group/class backgrounds", () => {
    const groupBg: TreeGroupBackgroundView = {
      image: "PSGroupBackground3",
      is_half_image: true,
      x: 100,
      y: 200,
    };
    const classBg: TreeClassBackgroundView = {
      ascendancy_name: "Invoker",
      class_name: "Monk",
      height: 1500,
      image: "ClassesInvoker",
      width: 1500,
      x: 1200,
      y: -600,
    };
    const graph = parseOptionalTreeGraphView(
      {
        class_backgrounds: [classBg],
        edges: [],
        group_backgrounds: [groupBg],
        nodes: [
          {
            ...BASE_NODE,
            active_effect_image: "Art/effect.png",
            active_icon: "Art/active.png",
            ascendancy: true,
            ascendancy_name: "Invoker",
            icon: "Art/icon.png",
            inactive_icon: "Art/inactive.png",
            is_expansion_socket: true,
          },
        ],
        version: "0_5",
      },
      COMMAND,
    );
    expect(graph?.group_backgrounds).toStrictEqual([groupBg]);
    expect(graph?.class_backgrounds).toStrictEqual([classBg]);
    expect(graph?.nodes[0]).toMatchObject({
      active_effect_image: "Art/effect.png",
      active_icon: "Art/active.png",
      ascendancy_name: "Invoker",
      icon: "Art/icon.png",
      inactive_icon: "Art/inactive.png",
      is_expansion_socket: true,
    });
  });

  it("rejects malformed visual metadata fields", () => {
    expect(() =>
      parseOptionalTreeGraphView(
        { edges: [], nodes: [{ ...BASE_NODE, icon: 123 }], version: "3_30" },
        COMMAND,
      ),
    ).toThrow("expected 'icon'");
    expect(() =>
      parseOptionalTreeGraphView(
        { edges: [], nodes: [{ ...BASE_NODE, is_expansion_socket: "yes" }], version: "3_30" },
        COMMAND,
      ),
    ).toThrow("expected 'is_expansion_socket'");
    expect(() =>
      parseOptionalTreeGraphView(
        {
          edges: [],
          group_backgrounds: [{ image: "PSGroupBackground1", is_half_image: "yes", x: 0, y: 0 }],
          nodes: [BASE_NODE],
          version: "3_30",
        },
        COMMAND,
      ),
    ).toThrow("expected 'is_half_image'");
    expect(() =>
      parseOptionalTreeGraphView(
        {
          class_backgrounds: [
            {
              class_name: "Monk",
              height: Number.NaN,
              image: "ClassesMonk",
              width: 100,
              x: 0,
              y: 0,
            },
          ],
          edges: [],
          nodes: [BASE_NODE],
          version: "0_5",
        },
        COMMAND,
      ),
    ).toThrow("expected 'height'");
  });
});
