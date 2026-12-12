// The depth list of upstream reads clearer with its numbers as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { Game } from "../../../backend/types";

/**
 * A choice of the node power depth list (`nodePowerMaxDepthSelect`): every node, a preset
 * distance, or a custom distance.
 */
type DepthChoice =
  | { readonly kind: "all" }
  | { readonly kind: "preset"; readonly depth: number }
  | { readonly kind: "custom"; readonly depth: number };

/** The preset distances of the list. */
const DEPTH_PRESETS: readonly number[] = [5, 10, 15];

/** `All` in `PoE` 1, and `5` in `PoE` 2 (`CalcsTab.nodePowerMaxDepth`). */
const DEFAULT_DEPTH: Readonly<Record<Game, DepthChoice>> = {
  poe1: { kind: "all" },
  poe2: { depth: 5, kind: "preset" },
};

/** The largest path distance of `choice`, or `null` for every node. */
function depthLimit(choice: DepthChoice): number | null {
  if (choice.kind === "all") {
    // oxlint-disable-next-line unicorn/no-null -- The request sends `null` for every node.
    return null;
  }
  return choice.depth;
}

export { DEFAULT_DEPTH, DEPTH_PRESETS, depthLimit };
export type { DepthChoice };
