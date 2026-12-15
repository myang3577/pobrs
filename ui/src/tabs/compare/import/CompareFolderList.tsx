// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game, SavedBuildList } from "../../../backend/types";
import type { JSX, KeyboardEvent } from "react";
import type { ListQuery, ListRow } from "../../../header/modals/builds/list-rules";
import { SEARCH_EXAMPLES, visibleRows } from "../../../header/modals/builds/list-rules";
import { useCallback, useMemo, useState } from "react";
import { BuildList } from "../../../header/modals/builds/list/BuildList";
import type { ListMoves } from "../../../header/modals/builds/moves/use-list-moves";
import type { RowHandlers } from "../../../header/modals/builds/list/BuildRow";
import type { SavedBuilds } from "../../../state/saved-builds/use-saved-builds";
import { SortSelect } from "../../../header/modals/builds/list/SortSelect";
import { focusSibling } from "../../../header/modals/builds/moves/use-list-moves";
import { useSavedList } from "../../../header/modals/builds/use-saved-list";

interface CompareFolderListProps {
  readonly game: Game;
  readonly savedBuilds: SavedBuilds;
  /** Imports the saved build at the path. */
  readonly onOpen: (path: string) => void;
  readonly onClose: () => void;
}

const FIRST_QUERY: ListQuery = { folder: "", search: "", sort: "name" };

function noAction(): void {
  // The popup has no Copy, Rename, or Delete of entries, as upstream disables them.
}

/** The list without the builds of the other game, which the comparison cannot import. */
function gameList(list: SavedBuildList, game: Game): SavedBuildList {
  return { builds: list.builds.filter((build) => build.game === game), folders: list.folders };
}

/**
 * The keys of a row, as upstream's popup list: Enter opens the row, and the arrows select the
 * next or the previous row. The popup has no copy, cut, delete, or drag of entries.
 */
function keyMoves(onOpen: (row: ListRow) => void): ListMoves {
  return {
    folderDropProps: () => ({}),
    isCut: () => false,
    rowProps: (row) => ({
      onKeyDown: (event: KeyboardEvent<HTMLDivElement>) => {
        if (event.key === "Enter") {
          event.preventDefault();
          onOpen(row);
        } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
          event.preventDefault();
          focusSibling(event.currentTarget, event.key === "ArrowDown");
        }
      },
    }),
  };
}

/**
 * The "Import from Folder" popup of upstream `OpenImportFolderPopup`: the search and the sort
 * above the build list of the Builds dialog, with its folders and character column, and Open and
 * Close below it. Opening a folder shows its builds; opening a build imports it.
 */
function CompareFolderList({
  game,
  savedBuilds,
  onOpen,
  onClose,
}: CompareFolderListProps): JSX.Element {
  const saved = useSavedList(savedBuilds.list);
  const [query, setQuery] = useState(FIRST_QUERY);
  const [selected, setSelected] = useState<ListRow>();
  const rows = visibleRows(gameList(saved.list, game), query);
  const open = useCallback(
    (row: ListRow): void => {
      if (row.kind === "folder") {
        setSelected(undefined);
        setQuery((last) => ({ ...last, folder: row.path }));
      } else {
        onOpen(row.path);
      }
    },
    [onOpen],
  );
  const handlers = useMemo<RowHandlers>(
    () => ({ onAction: noAction, onOpen: open, onSelect: setSelected }),
    [open],
  );
  return (
    <div className="compare-folder">
      <div className="builds-search">
        <input
          type="search"
          aria-label="Search"
          placeholder={SEARCH_EXAMPLES[game]}
          value={query.search}
          onChange={(event) => {
            setQuery({ ...query, search: event.target.value });
          }}
        />
        <SortSelect
          sort={query.sort}
          onChange={(sort) => {
            setQuery({ ...query, sort });
          }}
        />
      </div>
      {saved.banner !== undefined && <p role="alert">{saved.banner.message}</p>}
      <BuildList
        rows={rows}
        folder={query.folder}
        isSelected={(row) => row.kind === selected?.kind && row.path === selected.path}
        waiting={false}
        handlers={handlers}
        moves={keyMoves(open)}
        onOpenFolder={(folder) => {
          setSelected(undefined);
          setQuery({ ...query, folder });
        }}
      />
      <div className="row">
        <button
          type="button"
          disabled={selected === undefined}
          onClick={() => {
            if (selected !== undefined) {
              open(selected);
            }
          }}
        >
          Open
        </button>
        <button type="button" onClick={onClose}>
          Close
        </button>
      </div>
    </div>
  );
}

export { CompareFolderList };
