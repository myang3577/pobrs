// Test fixtures use numeric coordinates and JSON null payloads.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

import type { TreeClassBackgroundView, TreeGroupBackgroundView } from "../../types";
import { describe, expect, it } from "vitest";
import { parseOptionalTreeGraphView, parseTreeFields } from ".";
import { VALID_BUILD_VIEW } from "../../../testing/fixtures/build-view";

const COMMAND = "get_tree_viewport_data";

const BASE_NODE = {
  ascendancy: false,
  granted_skills: [],
  id: 1,
  kind: "mastery",
  mastery_effects: [],
  name: "Life Mastery",
  stats: [],
  unsupported_lines: [],
  x: 100,
  y: 200,
};

const SMALL_RADIUS = { color: "#bb6600", increased: false, inner: 0, label: "Small", outer: 840 };

function graphWithRadii(radii: unknown): ReturnType<typeof parseOptionalTreeGraphView> {
  return parseOptionalTreeGraphView(
    { edges: [], jewel_radii: radii, nodes: [BASE_NODE], version: "1_0" },
    COMMAND,
  );
}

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

  it("reads the attribute options and rejects an unknown attribute", () => {
    const attributeOptions = [
      { attribute: "strength", unlocked_by: [] },
      { attribute: "defences", unlocked_by: [46_454] },
    ];
    const tree = { attribute_options: attributeOptions, edges: [], nodes: [], version: "0_5" };
    expect(parseOptionalTreeGraphView(tree, COMMAND)?.attribute_options).toStrictEqual(
      attributeOptions,
    );
    const luck = { ...tree, attribute_options: [{ attribute: "luck", unlocked_by: [] }] };
    expect(() => parseOptionalTreeGraphView(luck, COMMAND)).toThrow("attribute");
  });

  it("reads the art of the image-only nodes", () => {
    const imageNodes = [
      { image: "Art/Center.png", x: 1, y: 2 },
      { image: "Art/Oracle.png", unlock_nodes: [5571], x: 3, y: 4 },
    ];
    const tree = { edges: [], image_nodes: imageNodes, nodes: [], version: "1_0" };
    expect(parseOptionalTreeGraphView(tree, COMMAND)?.image_nodes).toStrictEqual(imageNodes);
    const noImage = { ...tree, image_nodes: [{ x: 1, y: 2 }] };
    expect(() => parseOptionalTreeGraphView(noImage, COMMAND)).toThrow("image");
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
            connection_art: "CharacterPlanned",
            contain_jewel_socket: true,
            flavour_text: ["Born of winter wind."],
            icon: "Art/icon.png",
            inactive_icon: "Art/inactive.png",
            is_expansion_socket: true,
            reminder_text: ["(Requires an adjacent notable)"],
            unlock_ascendancy: "Oracle",
            unlock_nodes: [5571],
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
      connection_art: "CharacterPlanned",
      contain_jewel_socket: true,
      flavour_text: ["Born of winter wind."],
      icon: "Art/icon.png",
      inactive_icon: "Art/inactive.png",
      is_expansion_socket: true,
      reminder_text: ["(Requires an adjacent notable)"],
      unlock_ascendancy: "Oracle",
      unlock_nodes: [5571],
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
        { edges: [], nodes: [{ ...BASE_NODE, contain_jewel_socket: 1 }], version: "1_0" },
        COMMAND,
      ),
    ).toThrow("expected 'contain_jewel_socket'");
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

  it("rejects a malformed connector art name", () => {
    expect(() =>
      parseOptionalTreeGraphView(
        { edges: [], nodes: [{ ...BASE_NODE, connection_art: 1 }], version: "1_0" },
        COMMAND,
      ),
    ).toThrow("expected 'connection_art'");
  });

  it("rejects malformed reminder_text, flavour_text, and unlock constraint fields", () => {
    expect(() =>
      parseOptionalTreeGraphView(
        { edges: [], nodes: [{ ...BASE_NODE, unlock_ascendancy: 1 }], version: "0_5" },
        COMMAND,
      ),
    ).toThrow("expected 'unlock_ascendancy'");
    expect(() =>
      parseOptionalTreeGraphView(
        { edges: [], nodes: [{ ...BASE_NODE, unlock_nodes: ["5571"] }], version: "0_5" },
        COMMAND,
      ),
    ).toThrow("unlock_nodes");
    expect(() =>
      parseOptionalTreeGraphView(
        { edges: [], nodes: [{ ...BASE_NODE, reminder_text: [42] }], version: "3_30" },
        COMMAND,
      ),
    ).toThrow("expected 'reminder_text[0]'");
    expect(() =>
      parseOptionalTreeGraphView(
        { edges: [], nodes: [{ ...BASE_NODE, flavour_text: "not-array" }], version: "3_30" },
        COMMAND,
      ),
    ).toThrow("expected 'flavour_text'");
  });

  it("validates jewel_radii when present", () => {
    expect(graphWithRadii([SMALL_RADIUS])?.jewel_radii).toStrictEqual([SMALL_RADIUS]);
    expect(() => graphWithRadii("bad")).toThrow("jewel_radii");
  });

  it("rejects a jewel radius that cannot draw or has no #rrggbb color", () => {
    expect(() => graphWithRadii([{ ...SMALL_RADIUS, outer: 0 }])).toThrow("jewel_radii[0]");
    expect(() => graphWithRadii([{ ...SMALL_RADIUS, inner: 900 }])).toThrow("jewel_radii[0]");
    expect(() => graphWithRadii([{ ...SMALL_RADIUS, color: "^xBB6600" }])).toThrow(
      "jewel_radii[0].color",
    );
    expect(() => graphWithRadii([{ ...SMALL_RADIUS, increased: "no" }])).toThrow("increased");
  });
});

const VERSIONS = {
  active: "3_29",
  options: [
    { label: "3.29", version: "3_29" },
    { label: "3.30", version: "3_30" },
  ],
  target: "3_30",
};

/** A build view with only the given tree versions. */
function treeVersionsOf(tree_versions: unknown): unknown {
  const view = { ...VALID_BUILD_VIEW, tree_versions };
  return parseTreeFields(view, "get_build_view").tree_versions;
}

describe("tree versions of a build view", () => {
  it("reads the tree versions, and null without game data", () => {
    expect(treeVersionsOf(VERSIONS)).toStrictEqual(VERSIONS);
    expect(treeVersionsOf(null)).toBeNull();
  });

  it("rejects an option without a version", () => {
    expect(() => treeVersionsOf({ ...VERSIONS, options: [{ label: "3.29" }] })).toThrow("version");
  });
});
