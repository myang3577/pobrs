// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { PendingAction, PendingHandlers } from "../use-rows";
import { folderOf, nameOf } from "../list-rules";
import { DeleteQuestion } from "./DeleteQuestion";
import { EntryForm } from "./EntryForm";
import type { JSX } from "react";
import type { ListRow } from "../list-rules";
import { NewFolderForm } from "./NewFolderForm";

interface ActionPanelProps {
  readonly pending: PendingAction;
  /** The open folder, where a new folder goes. */
  readonly folder: string;
  /** Paths of all folders. */
  readonly folders: readonly string[];
  readonly busy: boolean;
  readonly handlers: PendingHandlers;
}

/** The title of the upstream popup of a copy or a rename, for example `Rename Build`. */
function formTitle(action: "copy" | "rename", { kind }: ListRow): string {
  const verb = { copy: "Copy", rename: "Rename" }[action];
  const noun = { build: "Build", folder: "Folder" }[kind];
  return `${verb} ${noun}`;
}

/** The folders that an entry can go into: a folder cannot go into itself. */
function targetFolders(folders: readonly string[], row: ListRow): readonly string[] {
  return folders.filter((path) => row.kind === "build" || !`${path}/`.startsWith(`${row.path}/`));
}

/** The form or question of the action that waits for the user, as the popups of upstream. */
function ActionPanel({ pending, folder, folders, busy, handlers }: ActionPanelProps): JSX.Element {
  function cancel(): void {
    handlers.onCancel();
  }
  if (pending.action === "newFolder") {
    return (
      <NewFolderForm
        folder={folder}
        busy={busy}
        onCreate={(path) => {
          handlers.onCreateFolder(path);
        }}
        onCancel={cancel}
      />
    );
  }
  const { action, row } = pending;
  if (action === "delete") {
    return (
      <DeleteQuestion
        row={row}
        busy={busy}
        onDelete={() => {
          handlers.onDelete(row);
        }}
        onCancel={cancel}
      />
    );
  }
  return (
    <EntryForm
      key={`${action}:${row.kind}:${row.path}`}
      title={formTitle(action, row)}
      nameLabel={`Enter the new name for this ${row.kind}:`}
      initialName={nameOf(row.path)}
      initialFolder={folderOf(row.path)}
      folders={targetFolders(folders, row)}
      busy={busy}
      onSubmit={(path) => {
        if (action === "copy") {
          handlers.onCopy(row, path);
        } else {
          handlers.onRename(row, path);
        }
      }}
      onCancel={cancel}
    />
  );
}

export { ActionPanel };
