// Shared fixtures of the node tooltip tests.

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

import { render, screen } from "@testing-library/react";
import type { ComponentProps } from "react";
import type { TreeNodeView } from "../../../backend/types";
import { TreeTooltip } from "./TreeTooltip";
import { createElement } from "react";

const LIFE_CHANGE = {
  after: 110,
  before: 100,
  delta: 10,
  improved: true,
  line: "+10 Life",
  stat: "Life",
};

const NODE: TreeNodeView = {
  ascendancy: false,
  ascendancy_name: null,
  granted_skills: [],
  id: 2,
  kind: "notable",
  mastery_effects: [],
  name: "Heavy Buffer",
  stats: ["+10 to Strength"],
  unsupported_lines: [],
  x: 0,
  y: 0,
};

const POINT = { x: 10, y: 10 };

type TooltipProps = ComponentProps<typeof TreeTooltip>;

/** Renders the tooltip of `NODE`, or of the node of `props.hover`, and returns it. */
function renderTooltip(props: Partial<TooltipProps>): HTMLElement {
  render(
    createElement(TreeTooltip, {
      containerSize: { height: 600, width: 800 },
      hover: { node: NODE, point: POINT },
      pathLength: 0,
      preview: undefined,
      ...props,
    }),
  );
  return screen.getByRole("tooltip");
}

function noop(): void {
  // The tests do not use the mastery handlers.
}

export { LIFE_CHANGE, NODE, POINT, noop, renderTooltip };
export type { TooltipProps };
