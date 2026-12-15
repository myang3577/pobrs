// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX, KeyboardEvent, RefObject } from "react";
import { NodePowerControl } from "./power/NodePowerControl";
import type { NodePowerState } from "./power/NodePowerControl";
import type { TreeBarControls } from "../overlay/tools/tree-bar-controls";
import { memo } from "react";

interface TreeToolbarProps {
  /** The controls of the tab around the search. */
  readonly controls?: TreeBarControls | undefined;
  /** Renders only the search input (Compare Tree footer of upstream `CompareTab.lua`). */
  readonly searchOnly?: boolean | undefined;
  readonly query: string;
  /** The search input, so the canvas keyboard shortcut `/` can focus it. */
  readonly searchInputRef?: RefObject<HTMLInputElement | null> | undefined;
  /** The power heatmap selector. Absent when the tree has no build to compare. */
  readonly power?: NodePowerState | undefined;
  readonly onQuery: (query: string) => void;
  readonly onNext: () => void;
  readonly onPrev: () => void;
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

type TreeSearchInputProps = Pick<
  TreeToolbarProps,
  "onNext" | "onPrev" | "onQuery" | "query" | "searchInputRef"
>;

function renderSearchInput(
  { query, searchInputRef, onQuery, onNext, onPrev }: TreeSearchInputProps,
  className?: string,
): JSX.Element {
  return (
    <label className={className}>
      <span className="visually-hidden">Search nodes</span>
      <input
        ref={searchInputRef}
        type="search"
        placeholder="Search"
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
 * The bar under the passive tree, in the order of the bottom bar of upstream `TreeTab.lua`: the
 * spec controls, the node search, "Find Timeless Jewel", and the node power controls. The convert
 * bar of an older tree is above it. The Compare tab shows only the search.
 */
function TreeToolbarView(props: TreeToolbarProps): JSX.Element {
  const { controls, power } = props;
  if (props.searchOnly === true) {
    return (
      <div className="tree-toolbar compare-tree-footer">
        {renderSearchInput(props, "compare-tree-search")}
      </div>
    );
  }
  return (
    <>
      {controls?.convert}
      <div className="tree-toolbar">
        {controls?.specs}
        {renderSearchInput(props)}
        {controls?.finder}
        {power !== undefined && <NodePowerControl power={power} />}
      </div>
    </>
  );
}

/** The toolbar renders again only when its props change, not on each pointer move over the tree. */
const TreeToolbar = memo(TreeToolbarView);

export { TreeToolbar };
export type { TreeToolbarProps };
