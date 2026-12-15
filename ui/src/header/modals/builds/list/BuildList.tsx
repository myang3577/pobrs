import type { JSX, RefObject } from "react";
import { useEffect, useRef } from "react";
import { BuildRow } from "./BuildRow";
import { FolderPath } from "./FolderPath";
import type { ListMoves } from "../moves/use-list-moves";
import type { ListRow } from "../list-rules";
import type { RowHandlers } from "./BuildRow";
import { joinPath } from "../list-rules";

interface BuildListProps {
  readonly rows: readonly ListRow[];
  /** The open folder, from which the rows show their paths. */
  readonly folder: string;
  readonly isSelected: (row: ListRow) => boolean;
  /** Whether an action waits for the user. The focus goes back to the list when it ends. */
  readonly waiting: boolean;
  readonly handlers: RowHandlers;
  readonly moves: ListMoves;
  readonly onOpenFolder: (path: string) => void;
}

const EMPTY = 0;

/**
 * Moves the focus to the selected row when the action ends and its form took the focus with it,
 * so that the focus does not fall to the page.
 */
function useFocusAfterAction(waiting: boolean): RefObject<HTMLDivElement | null> {
  const listRef = useRef<HTMLDivElement>(null);
  const wasWaiting = useRef(waiting);
  useEffect(() => {
    const ended = wasWaiting.current && !waiting;
    wasWaiting.current = waiting;
    const focused = document.activeElement;
    if (ended && (focused === null || focused === document.body)) {
      listRef.current?.querySelector<HTMLElement>('[aria-selected="true"]')?.focus();
    }
  }, [waiting]);
  return listRef;
}

/**
 * The folder path above the list, and the list of upstream `BuildListControl`: the rows of the
 * open folder, or of the search below it.
 */
function BuildList(props: BuildListProps): JSX.Element {
  const { rows, folder, isSelected, waiting, handlers, moves, onOpenFolder } = props;
  const listRef = useFocusAfterAction(waiting);
  return (
    <>
      <FolderPath
        folder={folder}
        folderDropProps={moves.folderDropProps}
        onOpenFolder={onOpenFolder}
      />
      {rows.length === EMPTY && <p className="muted">No saved builds.</p>}
      <div ref={listRef} role="listbox" className="builds-list" aria-label="Saved builds list">
        {rows.map((row) => (
          <BuildRow
            key={`${row.kind}:${row.path}`}
            row={row}
            shownPath={row.path.slice(joinPath(folder, "").length)}
            selected={isSelected(row)}
            handlers={handlers}
            moves={moves}
          />
        ))}
      </div>
    </>
  );
}

export { BuildList };
