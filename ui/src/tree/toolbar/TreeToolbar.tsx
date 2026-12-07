// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { AllocMode, AllocationCounts, Game, TreeNodeView } from "../../backend/types";
import { DUAL_POWER_SELECTION, NodePowerControl } from "./NodePowerControl";
import type { JSX, KeyboardEvent, RefObject } from "react";
import { memo, useMemo, useState } from "react";
import { AllocModeToggle } from "./AllocModeToggle";
import type { NodePowerState } from "./NodePowerControl";
import { PointSummary } from "./PointSummary";
import { TreeLegend } from "./TreeLegend";
import { countAllocation } from "./allocation-counts";

interface TreeToolbarProps {
  readonly game?: Game | undefined;
  readonly allocMode?: AllocMode | undefined;
  readonly onAllocMode?: ((mode: AllocMode) => void) | undefined;
  readonly query: string;
  /** The search input, so the canvas keyboard shortcut `/` can focus it. */
  readonly searchInputRef?: RefObject<HTMLInputElement | null> | undefined;
  /** The power heatmap selector. Absent when the tree has no build to compare. */
  readonly power?: NodePowerState | undefined;
  readonly nodes: readonly TreeNodeView[];
  readonly allocated: readonly number[];
  readonly allocationCounts?: AllocationCounts | undefined;
  /** Nodes of weapon set 1 and 2. `PoE` 2 only. */
  readonly weaponSet1Nodes?: readonly number[] | undefined;
  readonly weaponSet2Nodes?: readonly number[] | undefined;
  readonly matchCount: number;
  readonly onQuery: (query: string) => void;
  readonly onClear: () => void;
  readonly onNext: () => void;
  readonly onPrev: () => void;
  readonly onReset: () => void;
  readonly onFitAllocated: () => void;
  readonly onZoomIn: () => void;
  readonly onZoomOut: () => void;
}

const SEARCH_HELP =
  'Words must all match; commas separate alternatives. "quoted phrases" match exact text, ' +
  "-word or !word excludes, /regex/ matches a pattern, name:, stat:, oil:, and emotion: limit " +
  "the field, and is:notable, is:keystone, is:mastery, is:socket, is:small, is:cluster, " +
  "is:allocated, or is:unallocated filter the node. Enter selects the next match and Shift+Enter " +
  "the previous one.";

/** Enter selects the next match and Shift+Enter the previous one. */
function handleSearchKey(
  event: KeyboardEvent<HTMLInputElement>,
  step: Pick<TreeToolbarProps, "onNext" | "onPrev">,
): void {
  if (event.key !== "Enter") {
    return;
  }
  event.preventDefault();
  if (event.shiftKey) {
    step.onPrev();
  } else {
    step.onNext();
  }
}

/** Node search with Prev, Next, and Clear, zoom, view reset, allocated points, and tree counts. */
function TreeToolbarView(props: TreeToolbarProps): JSX.Element {
  const { query, nodes, allocated, allocationCounts, matchCount } = props;
  const fallback = useMemo((): AllocationCounts => {
    const counted = countAllocation(nodes, allocated);
    // Without backend counts, no budget is known.
    return {
      ...counted,
      budget_points: counted.points,
      max_ascendancy: 0,
      max_points: 0,
      total: allocated.length,
    };
  }, [nodes, allocated]);
  const counts = allocationCounts ?? fallback;
  const { onQuery, onClear, onNext, onPrev, onReset, onFitAllocated, onZoomIn, onZoomOut } = props;
  const { searchInputRef, power } = props;
  const [legendOpen, setLegendOpen] = useState(true);
  return (
    <>
      <div className="tree-toolbar">
        <label>
          Search nodes
          <input
            ref={searchInputRef}
            type="search"
            placeholder="Search nodes by name or stat..."
            title={SEARCH_HELP}
            value={query}
            onChange={(event) => {
              onQuery(event.target.value);
            }}
            onKeyDown={(event) => {
              handleSearchKey(event, { onNext, onPrev });
            }}
          />
        </label>
        <button type="button" disabled={matchCount === 0} onClick={onPrev}>
          Prev
        </button>
        <button type="button" disabled={matchCount === 0} onClick={onNext}>
          Next
        </button>
        <button type="button" disabled={query === ""} onClick={onClear}>
          Clear
        </button>
        <button type="button" aria-label="Zoom in" onClick={onZoomIn}>
          +
        </button>
        <button type="button" aria-label="Zoom out" onClick={onZoomOut}>
          -
        </button>
        <button type="button" onClick={onReset}>
          Reset view
        </button>
        <button type="button" title="Fit the allocated nodes" onClick={onFitAllocated}>
          Fit allocated
        </button>
        <button
          type="button"
          aria-pressed={legendOpen}
          onClick={() => {
            setLegendOpen((open) => !open);
          }}
        >
          Legend
        </button>
        <PointSummary
          counts={counts}
          weaponSet1={props.weaponSet1Nodes?.length ?? 0}
          weaponSet2={props.weaponSet2Nodes?.length ?? 0}
        />
        {props.game !== undefined && props.onAllocMode !== undefined && (
          <AllocModeToggle
            game={props.game}
            allocMode={props.allocMode ?? 0}
            onChange={props.onAllocMode}
          />
        )}
        {power !== undefined && <NodePowerControl power={power} />}
        <span className="muted">
          {nodes.length} nodes · {counts.total} allocated
          {query.trim() !== "" && ` · ${matchCount} matches`}
        </span>
      </div>
      {legendOpen && (
        <TreeLegend dualPower={power?.stat === DUAL_POWER_SELECTION} game={props.game ?? "poe1"} />
      )}
    </>
  );
}

/** The toolbar renders again only when its props change, not on each pointer move over the tree. */
const TreeToolbar = memo(TreeToolbarView);

export { TreeToolbar };
export type { TreeToolbarProps };
