// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";
import { useRef } from "react";
import { useSearchShortcut } from "../use-search-shortcut";

interface ConfigSearchBoxProps {
  readonly query: string;
  readonly showAll: boolean;
  readonly onChange: (query: string) => void;
  readonly onToggle: () => void;
}

/** The longest search of upstream. */
const SEARCH_LIMIT = 100;

function toggleLabel(showAll: boolean): string {
  if (showAll) {
    return "Hide Ineligible Configurations";
  }
  return "Show All Configurations";
}

/**
 * The search of upstream, which Ctrl+F focuses, with a clear button while it has text, and the
 * button that shows the options that the build does not use.
 */
function ConfigSearchBox({
  query,
  showAll,
  onChange,
  onToggle,
}: ConfigSearchBoxProps): JSX.Element {
  const input = useRef<HTMLInputElement>(null);
  useSearchShortcut(input);

  return (
    <div className="form-row config-search">
      <div className="config-search-field">
        <input
          ref={input}
          type="search"
          aria-label="Search"
          placeholder="Search"
          maxLength={SEARCH_LIMIT}
          value={query}
          onChange={(event) => {
            onChange(event.target.value);
          }}
        />
        {query !== "" && (
          <button
            type="button"
            aria-label="Clear search"
            onClick={() => {
              onChange("");
              input.current?.focus();
            }}
          >
            ×
          </button>
        )}
      </div>
      <button type="button" onClick={onToggle}>
        {toggleLabel(showAll)}
      </button>
    </div>
  );
}

export { ConfigSearchBox };
