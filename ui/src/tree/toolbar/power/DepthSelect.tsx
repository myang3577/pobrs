// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { DEPTH_PRESETS } from "./power-depth";
import type { DepthChoice } from "./power-depth";
import type { JSX } from "react";

const ALL = "All";
const CUSTOM = "Custom";

/** The value of `depth` in the depth list. */
function depthValue(depth: DepthChoice): string {
  if (depth.kind === "all") {
    return ALL;
  }
  if (depth.kind === "custom") {
    return CUSTOM;
  }
  return String(depth.depth);
}

/** The choice of a value of the depth list. A custom choice starts at `0`, as upstream does. */
function depthChoice(value: string): DepthChoice {
  if (value === ALL) {
    return { kind: "all" };
  }
  if (value === CUSTOM) {
    return { depth: 0, kind: "custom" };
  }
  return { depth: Number(value), kind: "preset" };
}

/** The digits of a custom depth (`%D`), as a number. */
function customDepth(text: string): number {
  return Number(text.replaceAll(/\D/gu, ""));
}

/** The node power depth list (`nodePowerMaxDepthSelect`) and its custom distance. */
function DepthSelect({
  depth,
  onDepth,
}: {
  readonly depth: DepthChoice;
  readonly onDepth: (depth: DepthChoice) => void;
}): JSX.Element {
  return (
    <>
      <select
        aria-label="Node power depth"
        title="Limit of Node distance to search (lower = faster)"
        value={depthValue(depth)}
        onChange={(event) => {
          onDepth(depthChoice(event.target.value));
        }}
      >
        <option value={ALL}>{ALL}</option>
        {DEPTH_PRESETS.map((preset) => (
          <option key={preset} value={String(preset)}>
            {preset}
          </option>
        ))}
        <option value={CUSTOM}>{CUSTOM}</option>
      </select>
      {depth.kind === "custom" && (
        <input
          aria-label="Custom node power depth"
          inputMode="numeric"
          value={String(depth.depth)}
          onChange={(event) => {
            onDepth({ depth: customDepth(event.target.value), kind: "custom" });
          }}
        />
      )}
    </>
  );
}

export { DepthSelect };
