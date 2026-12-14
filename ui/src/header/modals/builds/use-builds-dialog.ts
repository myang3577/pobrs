import type { DialogBanner, SavedList } from "./use-saved-list";
import type { ListQuery, ListRow } from "./list-rules";
import { folderOf, joinPath, visibleRows } from "./list-rules";
import { useMemo, useState } from "react";
import type { ListMoves } from "./moves/use-list-moves";
import type { SavedBuilds } from "../../../state/saved-builds/use-saved-builds";
import { useListMoves } from "./moves/use-list-moves";
import { useRows } from "./use-rows";
import { useSavedList } from "./use-saved-list";

/** What the Saved builds dialog works on, and what it reports. */
interface BuildsDialogContext {
  readonly savedBuilds: SavedBuilds;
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
   * Starts a new build, after the question about unsaved changes: upstream New and Ctrl+N. Absent
   * where the dialog saves the build before another action.
   */
  readonly onNewBuild?: (() => void) | undefined;
  /** Banner to show when the dialog opens, such as the result of a guarded XML open. */
  readonly initialBanner?: DialogBanner | undefined;
  readonly onClose: () => void;
}

interface BuildsDialog {
  readonly saved: SavedList;
  readonly query: ListQuery;
  readonly changeQuery: (next: Partial<ListQuery>) => void;
  /** The rows to show, in order. */
  readonly rows: readonly ListRow[];
  /** Paths of all folders. */
  readonly folders: readonly string[];
  readonly selection: ReturnType<typeof useRows>;
  readonly moves: ListMoves;
  /** Starts a new build and closes the dialog. Absent where the dialog cannot start one. */
  readonly startNewBuild: (() => void) | undefined;
  /** Saves the active build as `name` in the open folder. Resolves to whether it succeeded. */
  readonly save: (name: string) => Promise<boolean>;
}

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

/** The state and the actions of the Saved builds dialog. */
function useBuildsDialog(context: BuildsDialogContext): BuildsDialog {
  const { savedBuilds, onSaved, onClose, onNewBuild, initialBanner } = context;
  const saved = useSavedList(savedBuilds.list, initialBanner);
  const [query, changeQuery] = useListQuery(context.activeBuildName);
  const selection = useRows(context, saved, (folder) => {
    changeQuery({ folder, search: "" });
  });
  const startNewBuild = onNewBuild && closingFirst(onClose, onNewBuild);
  const moves = useListMoves({
    folder: query.folder,
    handlers: selection.handlers,
    list: saved.list,
    onNewBuild: startNewBuild,
    saved,
    savedBuilds,
  });
  const folders = useMemo(() => saved.list.folders.map(({ path }) => path), [saved.list]);
  async function save(name: string): Promise<boolean> {
    selection.clearPending();
    const path = joinPath(query.folder, name);
    const succeeded = await saved.change(async () => savedBuilds.save(path));
    if (succeeded) {
      selection.select({ kind: "build", path });
      onSaved?.();
    }
    return succeeded;
  }
  const rows = visibleRows(saved.list, query);
  return { changeQuery, folders, moves, query, rows, save, saved, selection, startNewBuild };
}

export { useBuildsDialog };
export type { BuildsDialogContext };
