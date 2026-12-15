// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// The set options are new on each render, as the sets of the build change.
/* oxlint-disable react-perf/jsx-no-new-array-as-prop */

import type { BuildView } from "../../../backend/types";
import { HeaderSelect } from "../../../header/HeaderSelect";
import type { JSX } from "react";
import type { Workbench } from "../../../state/use-workbench";
import { useRef } from "react";
import { useSearchShortcut } from "../../config/use-search-shortcut";

interface CompareConfigHeaderProps {
  /** The active build. */
  readonly build: BuildView;
  /** 0-based position of the compared build. */
  readonly index: number;
  readonly edits: Workbench["edits"];
  readonly query: string;
  readonly showAll: boolean;
  readonly onQuery: (query: string) => void;
  readonly onShowAll: (showAll: boolean) => void;
}

const MORE_THAN_ONE = 1;

/** The label of upstream's toggle button. */
function toggleLabel(showAll: boolean): string {
  if (showAll) {
    return "Hide Ineligible Configurations";
  }
  return "Show All Configurations";
}

/**
 * The header of upstream `LayoutConfigView` in 2 rows: the config set of the active build and
 * "Copy Config from Compare Build", then the search and the toggle. Ctrl+F focuses the search.
 */
function CompareConfigHeader(props: CompareConfigHeaderProps): JSX.Element {
  const { build, index, edits, query, showAll, onQuery, onShowAll } = props;
  const search = useRef<HTMLInputElement>(null);
  useSearchShortcut(search);
  return (
    <div className="compare-config-header">
      <HeaderSelect
        label="Config set:"
        ariaLabel="Your config set"
        disabled={build.config_sets.length <= MORE_THAN_ONE}
        value={String(build.active_config_set)}
        options={build.config_sets.map((set) => ({ label: set.title, value: String(set.id) }))}
        onChange={(value) => {
          void edits.handleSetActiveConfigSet(Number(value));
        }}
      />
      <button
        type="button"
        onClick={() => {
          void edits.handleCopyComparedConfig(index);
        }}
      >
        Copy Config from Compare Build
      </button>
      <input
        ref={search}
        type="search"
        aria-label="Search config options"
        placeholder="Search"
        value={query}
        onChange={(event) => {
          onQuery(event.target.value);
        }}
      />
      <button
        type="button"
        onClick={() => {
          onShowAll(!showAll);
        }}
      >
        {toggleLabel(showAll)}
      </button>
    </div>
  );
}

export { CompareConfigHeader };
