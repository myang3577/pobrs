// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { AllocMode, AllocationCounts, Game, TreeNodeView } from "../../backend/types";
import type { JSX, KeyboardEvent, ReactNode, RefObject } from "react";
import { AllocModeToggle } from "./AllocModeToggle";
import { NodePowerControl } from "./power/NodePowerControl";
import type { NodePowerState } from "./power/NodePowerControl";
import { WeaponSetPoints } from "./points/PointSummary";
import { memo } from "react";

interface TreeToolbarProps {
  /** Tree spec, compare, reset, jewel, and finder controls at the start of the bar. */
  readonly extras?: ReactNode;
  /** Renders only the search input (Compare Tree footer of upstream `CompareTab.lua`). */
  readonly searchOnly?: boolean | undefined;
  readonly game?: Game | undefined;
  readonly allocMode?: AllocMode | undefined;
  readonly weaponSetCount?: number | undefined;
  readonly onAllocMode?: ((mode: AllocMode) => void) | undefined;
  readonly query: string;
  /** The search input, so the canvas keyboard shortcut `/` can focus it. */
  readonly searchInputRef?: RefObject<HTMLInputElement | null> | undefined;
  /** The power heatmap selector. Absent when the tree has no build to compare. */
  readonly power?: NodePowerState | undefined;
  readonly nodes: readonly TreeNodeView[];
  readonly allocated: readonly number[];
  readonly allocationCounts?: AllocationCounts | undefined;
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

interface TreeSearchInputProps {
  readonly className?: string | undefined;
  readonly placeholder: string;
  readonly query: string;
  readonly searchInputRef?: RefObject<HTMLInputElement | null> | undefined;
  readonly onQuery: (query: string) => void;
  readonly onNext: () => void;
  readonly onPrev: () => void;
}

function renderSearchInput({
  className,
  placeholder,
  query,
  searchInputRef,
  onQuery,
  onNext,
  onPrev,
}: TreeSearchInputProps): JSX.Element {
  return (
    <label className={className}>
      <span className="visually-hidden">Search nodes</span>
      <input
        ref={searchInputRef}
        type="search"
        placeholder={placeholder}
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
  );
}

/**
 * The bar under the passive tree, like the bottom bar of upstream `TreeTab.lua`: the extras, node
 * search with Prev, Next, and Clear, zoom, view reset, allocation mode and weapon
 * set points, node power, and counts.
 */
function TreeToolbarView(props: TreeToolbarProps): JSX.Element {
  const { query, nodes, allocated, allocationCounts, matchCount } = props;
  const allocatedTotal = allocationCounts?.total ?? allocated.length;
  const { onQuery, onClear, onNext, onPrev, onReset, onFitAllocated, onZoomIn, onZoomOut } = props;
  const { searchInputRef, power } = props;
  if (props.searchOnly === true) {
    return (
      <div className="tree-toolbar compare-tree-footer">
        {renderSearchInput({
          className: "compare-tree-search",
          onNext,
          onPrev,
          onQuery,
          placeholder: "Search",
          query,
          searchInputRef,
        })}
      </div>
    );
  }
  return (
    <div className="tree-toolbar">
      {props.extras}
      {renderSearchInput({
        onNext,
        onPrev,
        onQuery,
        placeholder: "Search nodes...",
        query,
        searchInputRef,
      })}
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
      {props.game !== undefined && props.onAllocMode !== undefined && (
        <AllocModeToggle
          game={props.game}
          allocMode={props.allocMode ?? 0}
          weaponSetCount={props.weaponSetCount}
          onChange={props.onAllocMode}
        />
      )}
      {allocationCounts?.weapon_sets !== undefined && (
        <WeaponSetPoints sets={allocationCounts.weapon_sets} />
      )}
      {power !== undefined && <NodePowerControl power={power} />}
      <span className="muted">
        {nodes.length} nodes · {allocatedTotal} allocated
        {query.trim() !== "" && ` · ${matchCount} matches`}
      </span>
    </div>
  );
}

/** The toolbar renders again only when its props change, not on each pointer move over the tree. */
const TreeToolbar = memo(TreeToolbarView);

export { TreeToolbar };
export type { TreeToolbarProps };
