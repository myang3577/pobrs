// Node IDs and geometry values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import type { JSX } from "react";
import { TreeOverlay } from "../../TreeOverlay";
import { createElement } from "react";
import { indexAnnotations } from "../../../draw/annotations";

const ANNOTATIONS = indexAnnotations({
  anointed_nodes: [],
  class_start_paths: [],
  jewel_radii: [],
  threshold_sockets: [{ attributes: ["strength", "intelligence"], socket_id: 7 }],
  timeless_nodes: [],
});

function noop(): void {
  // The test does not use the mastery handlers.
}

/** The overlay with the tooltip of the socket `id`. */
function socketOverlay(id: number): JSX.Element {
  const node = {
    ascendancy: false,
    ascendancy_name: null,
    granted_skills: [],
    id,
    kind: "socket",
    mastery_effects: [],
    name: "Jewel Socket",
    stats: [],
    unsupported_lines: [],
    x: 0,
    y: 0,
  } as const;
  return createElement(TreeOverlay, {
    annotations: ANNOTATIONS,
    containerSize: { height: 600, width: 800 },
    hover: { node, point: { x: 10, y: 10 } },
    masteryEffects: {},
    onCloseMastery: noop,
    onSetMasteryEffect: undefined,
    onUnallocateMastery: noop,
    pathLength: 0,
    preview: undefined,
    selectedMastery: undefined,
  });
}

describe("threshold jewel lines", () => {
  it("show the threshold jewels that the build supports at the hovered socket", () => {
    const { rerender } = render(socketOverlay(7));
    const text = screen.getByRole("tooltip").textContent;
    rerender(socketOverlay(8));

    expect(text).toContain(
      "Can support Strength threshold jewelsCan support Intelligence threshold jewels",
    );
    expect(screen.getByRole("tooltip").textContent).not.toContain("threshold");
  });
});
