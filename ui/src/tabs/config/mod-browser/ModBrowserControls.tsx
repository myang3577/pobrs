// Inline handlers are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// DOM events and refs are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX, KeyboardEvent, RefObject, SyntheticEvent } from "react";
import { ModBrowserHelp } from "./ModBrowserHelp";

const MAX_SEARCH_LENGTH = 100;
const EMPTY = 0;

interface ModBrowserControlsProps {
  readonly query: string;
  readonly canAdd: boolean;
  readonly searchRef: RefObject<HTMLInputElement | null>;
  readonly onQueryChange: (next: string) => void;
  readonly onKeyDown: (event: KeyboardEvent<HTMLInputElement>) => void;
  readonly onSubmit: (event: SyntheticEvent) => void;
  readonly onCancel: () => void;
}

/** Search bar, Add/Cancel buttons, and `?` help footer of the Mod Browser popup. */
function ModBrowserControls({
  query,
  canAdd,
  searchRef,
  onQueryChange,
  onKeyDown,
  onSubmit,
  onCancel,
}: ModBrowserControlsProps): JSX.Element {
  return (
    <form className="mod-browser-form" onSubmit={onSubmit}>
      <div className="mod-browser-search">
        <label htmlFor="mod-browser-search">Search:</label>
        <div className="mod-browser-search-field">
          <input
            ref={searchRef}
            id="mod-browser-search"
            type="text"
            maxLength={MAX_SEARCH_LENGTH}
            value={query}
            onChange={(event) => {
              onQueryChange(event.target.value);
            }}
            onKeyDown={onKeyDown}
          />
          {query.length > EMPTY && (
            <button
              type="button"
              className="mod-browser-clear"
              aria-label="Clear search"
              onClick={() => {
                onQueryChange("");
                searchRef.current?.focus();
              }}
            >
              X
            </button>
          )}
        </div>
      </div>
      <div className="mod-browser-actions">
        <button type="submit" disabled={!canAdd}>
          Add
        </button>
        <button type="button" onClick={onCancel}>
          Cancel
        </button>
      </div>
      <ModBrowserHelp />
    </form>
  );
}

export { ModBrowserControls };
