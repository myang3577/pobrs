// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import { folderOf, joinPath, nameOf, visibleRows } from "./list-rules";
import { useMemo, useState } from "react";
import { BuildRow } from "./BuildRow";
import type { JSX } from "react";
import type { ListQuery } from "./list-rules";
import { ListToolbar } from "./ListToolbar";
import { Modal } from "../Modal";
import { SaveForm } from "./SaveForm";
import type { SavedBuilds } from "../../../state/saved-builds/use-saved-builds";
import { useListMoves } from "./moves/use-list-moves";
import { useRows } from "./use-rows";
import { useSavedList } from "./use-saved-list";

interface BuildsModalProps {
  readonly savedBuilds: SavedBuilds;
  /** Whether a build exists to save. */
  readonly canSave: boolean;
  /** Path of the saved build that is active, or `null` for an untitled build. */
  readonly activeBuildName: string | null;
  /**
   * Whether a load drops changes of the active build, so that it needs the question first. It reads
   * the state when the user clicks, because a draft does not render the dialog again.
   */
  readonly hasUnsavedChanges: () => boolean;
  /** Loads a build after the question about unsaved changes. */
  readonly onGuardedLoad: (name: string) => void;
  /** Runs after a save from the dialog. */
  readonly onSaved?: (() => void) | undefined;
  /**
   * Starts a new build, after the question about unsaved changes: upstream Ctrl+N. Absent where
   * the dialog saves the build before another action.
   */
  readonly onNewBuild?: (() => void) | undefined;
  readonly onClose: () => void;
}

const EMPTY = 0;

/** The search, sort, and open folder of the list, and the function that changes them. */
function useListQuery(
  activeBuildName: string | null,
): readonly [ListQuery, (next: Partial<ListQuery>) => void] {
  const [query, setQuery] = useState<ListQuery>({
    folder: folderOf(activeBuildName ?? ""),
    search: "",
    sort: "name",
  });
  function changeQuery(next: Partial<ListQuery>): void {
    setQuery((previous) => ({ ...previous, ...next }));
  }
  return [query, changeQuery];
}

/** Closes the dialog, then runs `action`. */
function closingFirst(onClose: () => void, action: () => void): () => void {
  return () => {
    onClose();
    action();
  };
}

/** Saves the active build by name, and loads, renames, copies, or deletes saved builds. */
function BuildsModal(props: BuildsModalProps): JSX.Element {
  const { savedBuilds, canSave, activeBuildName, onSaved, onClose, onNewBuild } = props;
  const saved = useSavedList(savedBuilds.list);
  const { list, error, busy, change } = saved;
  const [query, changeQuery] = useListQuery(activeBuildName);
  const { actionOn, clearPending, handlers } = useRows(props, saved, (folder) => {
    changeQuery({ folder, search: "" });
  });
  const moves = useListMoves({
    folder: query.folder,
    handlers,
    list,
    onNewBuild: onNewBuild && closingFirst(onClose, onNewBuild),
    saved,
    savedBuilds,
  });
  const rows = visibleRows(list, query);
  const folders = useMemo(() => list.folders.map(({ path }) => path), [list]);

  async function save(name: string): Promise<boolean> {
    clearPending();
    const succeeded = await change(async () => savedBuilds.save(joinPath(query.folder, name)));
    if (succeeded) {
      onSaved?.();
    }
    return succeeded;
  }

  return (
    <Modal title="Saved builds" onClose={onClose}>
      <SaveForm
        initialName={nameOf(activeBuildName ?? "")}
        isSaveAs={(name) =>
          activeBuildName !== null &&
          name !== "" &&
          joinPath(query.folder, name) !== activeBuildName
        }
        disabled={busy || !canSave}
        onSave={save}
      />
      {error !== "" && (
        <p role="alert" className="banner error">
          {error}
        </p>
      )}
      <ListToolbar
        query={query}
        busy={busy}
        onChange={changeQuery}
        folderDropProps={moves.folderDropProps}
        onNewFolder={async (path) => change(async () => savedBuilds.createFolder(path))}
      />
      {rows.length === EMPTY && <p className="muted">No saved builds.</p>}
      <ul className="builds-list" aria-label="Saved builds list">
        {rows.map((row) => (
          <BuildRow
            key={`${row.kind}:${row.path}`}
            row={row}
            shownPath={row.path.slice(joinPath(query.folder, "").length)}
            active={row.kind === "build" && row.path === activeBuildName}
            busy={busy}
            action={actionOn(row)}
            folders={folders}
            handlers={handlers}
            moves={moves}
          />
        ))}
      </ul>
    </Modal>
  );
}

export { BuildsModal };
