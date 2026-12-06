// Tauri IPC payloads of the passive tree annotations of a build view.

import type {
  AnointedNode,
  JewelRadiusHighlight,
  PassiveTreeAnnotations,
  TimelessNodeAnnotation,
} from "../../tree-annotations";
import {
  expectArray,
  expectBoolean,
  expectNumber,
  expectRecord,
  expectString,
  invalidResponse,
  parseNumberArray,
  parseStringArray,
} from "../primitives";

function parseAnointedNode(value: unknown, command: string, field: string): AnointedNode {
  const obj = expectRecord(value, command, field);
  return {
    name: expectString(obj, "name", command),
    node_id: expectNumber(obj, "node_id", command),
    source: expectString(obj, "source", command),
  };
}

function parseTimelessNode(value: unknown, command: string, field: string): TimelessNodeAnnotation {
  const obj = expectRecord(value, command, field);
  return {
    display_name: expectString(obj, "display_name", command),
    jewel_name: expectString(obj, "jewel_name", command),
    node_id: expectNumber(obj, "node_id", command),
    original_name: expectString(obj, "original_name", command),
    replaced: expectBoolean(obj, "replaced", command),
    stats: parseStringArray(obj, "stats", command),
  };
}

const NO_RADIUS = 0;

/** A jewel ring. The canvas cannot draw a ring with a negative or inverted radius. */
function parseJewelRadius(value: unknown, command: string, field: string): JewelRadiusHighlight {
  const obj = expectRecord(value, command, field);
  const inner = expectNumber(obj, "inner_radius", command);
  const outer = expectNumber(obj, "outer_radius", command);
  if (inner < NO_RADIUS || outer <= NO_RADIUS || inner > outer) {
    throw invalidResponse(
      command,
      `expected '${field}' to have 0 <= 'inner_radius' <= 'outer_radius' and 'outer_radius' > 0`,
    );
  }
  return {
    affected_nodes: parseNumberArray(obj, "affected_nodes", command),
    inner_radius: inner,
    item_name: expectString(obj, "item_name", command),
    outer_radius: outer,
    socket_id: expectNumber(obj, "socket_id", command),
  };
}

/** The `tree_annotations` field of a build view. */
function parseTreeAnnotations(
  obj: Readonly<Record<string, unknown>>,
  command: string,
): PassiveTreeAnnotations {
  const annotations = expectRecord(obj["tree_annotations"], command, "'tree_annotations'");
  return {
    anointed_nodes: expectArray(annotations, "anointed_nodes", command).map((entry, index) =>
      parseAnointedNode(entry, command, `tree_annotations.anointed_nodes[${index}]`),
    ),
    jewel_radii: expectArray(annotations, "jewel_radii", command).map((entry, index) =>
      parseJewelRadius(entry, command, `tree_annotations.jewel_radii[${index}]`),
    ),
    timeless_nodes: expectArray(annotations, "timeless_nodes", command).map((entry, index) =>
      parseTimelessNode(entry, command, `tree_annotations.timeless_nodes[${index}]`),
    ),
  };
}

export { parseTreeAnnotations };
