// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { SORT_LABELS, SORT_MODES, hasSeparator, joinPath } from "./list-rules";
import type { JSX } from "react";
import type { ListMoves } from "./moves/use-list-moves";
import type { ListQuery } from "./list-rules";
import { NameHint } from "./NameHint";
import { useState } from "react";

interface ListToolbarProps {
  readonly query: ListQuery;
  readonly busy: boolean;
  readonly onChange: (change: Partial<ListQuery>) => void;
  /** Creates a folder at the path. Resolves to whether it succeeded. */
  readonly onNewFolder: (path: string) => Promise<boolean>;
  /** The drop of a dragged entry on a folder of the path. */
  readonly folderDropProps: ListMoves["folderDropProps"];
}

interface PathPart {
  readonly name: string;
  readonly path: string;
}

/** The folders from the builds directory to `folder`. */
function pathParts(folder: string): readonly PathPart[] {
  const parts: PathPart[] = [{ name: "All builds", path: "" }];
  for (const name of folder.split("/").filter(Boolean)) {
    parts.push({ name, path: joinPath(parts.at(-1)?.path ?? "", name) });
  }
  return parts;
}

/** The folders from the builds directory to the open folder, as buttons. */
function renderFolderPath({ query, onChange, folderDropProps }: ListToolbarProps): JSX.Element {
  return (
    <nav aria-label="Folder path" className="builds-path">
      {pathParts(query.folder).map(({ name, path }) => (
        <button
          key={path}
          type="button"
          aria-current={path === query.folder}
          {...folderDropProps(path)}
          onClick={() => {
            onChange({ folder: path });
          }}
        >
          {name}
        </button>
      ))}
    </nav>
  );
}

/** The folder path, the new folder form, the search, and the sort of the saved build list. */
function ListToolbar(props: ListToolbarProps): JSX.Element {
  const { query, busy, onChange, onNewFolder } = props;
  const [folderName, setFolderName] = useState("");
  const trimmed = folderName.trim();
  const separated = hasSeparator(trimmed);
  return (
    <div className="builds-toolbar">
      {renderFolderPath(props)}
      <form
        className="builds-new-folder"
        onSubmit={(event) => {
          event.preventDefault();
          void (async (): Promise<void> => {
            if (await onNewFolder(joinPath(query.folder, trimmed))) {
              setFolderName("");
            }
          })();
        }}
      >
        <input
          type="text"
          aria-label="New folder name"
          placeholder="New folder"
          value={folderName}
          onChange={(event) => {
            setFolderName(event.target.value);
          }}
        />
        <button type="submit" disabled={busy || trimmed === "" || separated}>
          Create folder
        </button>
        {separated && <NameHint />}
      </form>
      <input
        type="search"
        aria-label="Search builds"
        placeholder="Search, for example class:witch name"
        value={query.search}
        onChange={(event) => {
          onChange({ search: event.target.value });
        }}
      />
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
    </div>
  );
}

export { ListToolbar };
