// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Zero is the comparison tiebreaker.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { compareNatural, folderOf, hasSeparator, nameOf } from "./builds/list-rules";
import type { JSX } from "react";
import { NameHint } from "./builds/forms/NameHint";
import type { SavedBuildList } from "../../backend/types";
import { useState } from "react";

type FolderSortMode = "edited" | "name";

interface FolderEntry {
  readonly path: string;
  readonly name: string;
  readonly modified: number | null;
}

/** Direct child folders of `folder`, sorted by name or last modified time. */
function childFoldersOf(
  list: SavedBuildList,
  folder: string,
  sort: FolderSortMode,
): readonly FolderEntry[] {
  return list.folders
    .filter((entry) => folderOf(entry.path) === folder)
    .map((entry) => ({ modified: entry.modified, name: nameOf(entry.path), path: entry.path }))
    .toSorted((left, right) => {
      if (sort === "edited") {
        const order = (right.modified ?? 0) - (left.modified ?? 0);
        if (order !== 0) {
          return order;
        }
      }
      return compareNatural(left.name, right.name);
    });
}

function folderDisplayPath(folder: string): string {
  if (folder === "") {
    return "Builds";
  }
  return `Builds/${folder}`;
}

interface FolderListViewProps {
  readonly folder: string;
  readonly folders: readonly FolderEntry[];
  readonly busy: boolean;
  readonly onOpenFolder: (folder: string) => void;
}

function folderListView({ folder, folders, busy, onOpenFolder }: FolderListViewProps): JSX.Element {
  return (
    <ul className="builds-list save-as-folder-list" aria-label="Save folder list">
      {folder !== "" && (
        <li>
          <button
            type="button"
            disabled={busy}
            onClick={() => {
              onOpenFolder(folderOf(folder));
            }}
          >
            ..
          </button>
        </li>
      )}
      {folders.map((entry) => (
        <li key={entry.path}>
          <button
            type="button"
            disabled={busy}
            onClick={() => {
              onOpenFolder(entry.path);
            }}
          >
            &gt;&gt; {entry.name}
          </button>
        </li>
      ))}
    </ul>
  );
}

interface SaveAsFolderBrowserProps {
  readonly list: SavedBuildList;
  readonly folder: string;
  readonly sort: FolderSortMode;
  readonly busy: boolean;
  readonly onSortChange: (sort: FolderSortMode) => void;
  readonly onOpenFolder: (folder: string) => void;
  readonly onCreateFolder: (name: string) => Promise<boolean>;
}

/** Folder toolbar and list of upstream `Build:OpenSaveAsPopup`. */
function SaveAsFolderBrowser({
  list,
  folder,
  sort,
  busy,
  onSortChange,
  onOpenFolder,
  onCreateFolder,
}: SaveAsFolderBrowserProps): JSX.Element {
  const [creating, setCreating] = useState(false);
  const [newFolder, setNewFolder] = useState("");
  const trimmedFolder = newFolder.trim();
  const badFolder = hasSeparator(trimmedFolder);
  const folders = childFoldersOf(list, folder, sort);

  async function submitFolder(): Promise<void> {
    if (trimmedFolder === "" || badFolder) {
      return;
    }
    if (await onCreateFolder(trimmedFolder)) {
      setNewFolder("");
      setCreating(false);
    }
  }

  return (
    <div className="save-as-folders">
      <div className="save-as-folder-bar">
        <span className="muted">Folder: {folderDisplayPath(folder)}</span>
        <button
          type="button"
          disabled={busy}
          onClick={() => {
            setCreating((prev) => !prev);
            setNewFolder("");
          }}
        >
          New Folder...
        </button>
        <select
          aria-label="Sort folders"
          value={sort}
          onChange={(event) => {
            if (event.target.value === "edited" || event.target.value === "name") {
              onSortChange(event.target.value);
            }
          }}
        >
          <option value="name">Sort By Name</option>
          <option value="edited">Sort By Last Edited</option>
        </select>
      </div>
      {creating && (
        <div className="save-as-new-folder">
          <input
            type="text"
            aria-label="New folder name"
            placeholder="Folder name"
            value={newFolder}
            onChange={(event) => {
              setNewFolder(event.target.value);
            }}
            onKeyDown={(event) => {
              if (event.key === "Enter") {
                event.preventDefault();
                void submitFolder();
              }
            }}
          />
          <button
            type="button"
            disabled={busy || trimmedFolder === "" || badFolder}
            onClick={() => {
              void submitFolder();
            }}
          >
            Create
          </button>
          {badFolder && <NameHint />}
        </div>
      )}
      {folderListView({ busy, folder, folders, onOpenFolder })}
    </div>
  );
}

export { SaveAsFolderBrowser };
export type { FolderSortMode };
