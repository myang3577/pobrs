// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { describe, expect, it } from "vitest";
import type { PassiveTreeAnnotations } from "../../tree-annotations";
import { parseTreeAnnotations } from "./tree-annotations";

const COMMAND = "get_build_view";

const ANNOTATIONS = {
  anointed_nodes: [{ name: "Heavy Buffer", node_id: 15, source: "Glyph Charm" }],
  class_start_paths: [{ distance: 2, nodes: [10, 12, 14, 1], scales_jewel: true, socket_id: 10 }],
  jewel_radii: [
    {
      affected_nodes: [11, 15],
      increased: false,
      inner_radius: 0,
      item_name: "Ring Eye",
      outer_radius: 960,
      socket_id: 10,
    },
  ],
  threshold_sockets: [{ attributes: ["strength", "intelligence"], socket_id: 10 }],
  timeless_nodes: [
    {
      display_name: "Ritual of Might",
      jewel_name: "Lethal Pride",
      node_id: 15,
      original_name: "Heavy Buffer",
      replaced: true,
      stats: ["+20 to Strength"],
    },
  ],
};

function parse(annotations: unknown): PassiveTreeAnnotations {
  return parseTreeAnnotations({ tree_annotations: annotations }, COMMAND);
}

describe("tree annotation validation", () => {
  it("reads anointed, timeless, jewel radius, and threshold socket annotations", () => {
    expect(parse(ANNOTATIONS)).toStrictEqual(ANNOTATIONS);
  });

  it("rejects missing or malformed annotations", () => {
    expect(() => parseTreeAnnotations({}, COMMAND)).toThrow("tree_annotations");
    expect(() => parse({ ...ANNOTATIONS, anointed_nodes: [{ name: "X", node_id: 1 }] })).toThrow(
      "source",
    );
    expect(() => parse({ ...ANNOTATIONS, timeless_nodes: [{}] })).toThrow("display_name");
    const radius = { ...ANNOTATIONS.jewel_radii[0], outer_radius: Number.POSITIVE_INFINITY };
    expect(() => parse({ ...ANNOTATIONS, jewel_radii: [radius] })).toThrow("outer_radius");
    expect(() => parse({ ...ANNOTATIONS, jewel_radii: "none" })).toThrow("jewel_radii");
  });

  it("rejects a threshold socket with an unknown attribute", () => {
    const luck = [{ attributes: ["luck"], socket_id: 10 }];
    expect(() => parse({ ...ANNOTATIONS, threshold_sockets: luck })).toThrow("threshold");
  });

  it.each([
    ["a negative inner radius", -1, 960],
    ["a zero outer radius", 0, 0],
    ["a negative outer radius", 0, -960],
    ["an inner radius past the outer radius", 1680, 1320],
  ])("rejects a jewel ring with %s", (_label, inner, outer) => {
    const radius = { ...ANNOTATIONS.jewel_radii[0], inner_radius: inner, outer_radius: outer };
    expect(() => parse({ ...ANNOTATIONS, jewel_radii: [radius] })).toThrow(
      "tree_annotations.jewel_radii[0]",
    );
  });

  it("reads a jewel ring that does not start at the socket", () => {
    const radius = { ...ANNOTATIONS.jewel_radii[0], inner_radius: 1320, outer_radius: 1680 };
    expect(parse({ ...ANNOTATIONS, jewel_radii: [radius] }).jewel_radii).toStrictEqual([radius]);
  });
});
