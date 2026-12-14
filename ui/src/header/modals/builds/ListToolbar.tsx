// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ListQuery, ListRow } from "./list-rules";
import type { RowAction, RowHandlers } from "./list/BuildRow";
import { SORT_LABELS, SORT_MODES } from "./list-rules";
import type { Game } from "../../../backend/types";
import type { JSX } from "react";

interface ListToolbarProps {
  readonly game: Game;
  readonly query: ListQuery;
  readonly busy: boolean;
  /** The selected row, whose actions Open, Copy, Rename, and Delete run. */
  readonly selected: ListRow | undefined;
  readonly handlers: RowHandlers;
  readonly onChange: (change: Partial<ListQuery>) => void;
  /** Starts a new build. Absent where the dialog saves the build before another action. */
  readonly onNewBuild: (() => void) | undefined;
  /** Starts the New Folder form. */
  readonly onNewFolder: () => void;
}

/** The example in the search box of upstream `BuildList.lua`, with a class of the game. */
const SEARCH_EXAMPLES: Readonly<Record<Game, string>> = {
  poe1: "(e.g. class:assassin myfilename)",
  poe2: "(e.g. class:invoker myfilename)",
};

/** The buttons of upstream `BuildList.lua` that act on the selected row, in its order. */
const SELECTION_ACTIONS: readonly { readonly label: string; readonly action: RowAction }[] = [
  { action: "copy", label: "Copy" },
  { action: "rename", label: "Rename" },
  { action: "delete", label: "Delete" },
];

/** The sort drop-down of upstream `BuildList.lua`. */
function renderSort({ query, onChange }: ListToolbarProps): JSX.Element {
  return (
    <select
      aria-label="Sort builds"
      value={query.sort}
      onChange={(event) => {
        const sort = SORT_MODES.find((mode) => mode === event.target.value);
        if (sort !== undefined) {
          onChange({ sort });
        }
      }}
    >
      {SORT_MODES.map((mode) => (
        <option key={mode} value={mode}>
          {SORT_LABELS[mode]}
        </option>
      ))}
    </select>
  );
}

/**
 * The controls above the list, as upstream `BuildList.lua`: New, New Folder, the actions on the
 * selected row, and the sort in one row, and the search in the row below.
 */
function ListToolbar(props: ListToolbarProps): JSX.Element {
  const { game, query, busy, selected, handlers, onChange, onNewBuild, onNewFolder } = props;
  const noSelection = busy || selected === undefined;
  return (
    <>
      <div className="builds-toolbar">
        <button
          type="button"
          disabled={onNewBuild === undefined}
          onClick={() => {
            onNewBuild?.();
          }}
        >
          New
        </button>
        <button type="button" disabled={busy} onClick={onNewFolder}>
          New Folder
        </button>
        <button
          type="button"
          disabled={noSelection}
          onClick={() => {
            if (selected !== undefined) {
              handlers.onOpen(selected);
            }
          }}
        >
          Open
        </button>
        {SELECTION_ACTIONS.map(({ action, label }) => (
          <button
            key={action}
            type="button"
            disabled={noSelection}
            onClick={() => {
              if (selected !== undefined) {
                handlers.onAction(selected, action);
              }
            }}
          >
            {label}
          </button>
        ))}
        {renderSort(props)}
      </div>
      <label className="builds-search">
        Search
        <input
          type="search"
          placeholder={SEARCH_EXAMPLES[game]}
          value={query.search}
          onChange={(event) => {
            onChange({ search: event.target.value });
          }}
        />
      </label>
    </>
  );
}

export { ListToolbar };
