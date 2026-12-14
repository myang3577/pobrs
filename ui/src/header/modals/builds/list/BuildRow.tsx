// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { JSX } from "react";
import type { ListMoves } from "../moves/use-list-moves";
import type { ListRow } from "../list-rules";
import { characterText } from "../list-rules";

/** What the user does with the selected row after the toolbar or a key asks for it. */
type RowAction = "copy" | "delete" | "rename";

/** The actions on a row of the list. */
interface RowHandlers {
  /** Makes the row the selected row, whose actions the toolbar runs. */
  readonly onSelect: (row: ListRow) => void;
  /** Opens a folder or loads a build. */
  readonly onOpen: (row: ListRow) => void;
  /** Starts an action. */
  readonly onAction: (row: ListRow, action: RowAction) => void;
}

interface BuildRowProps {
  readonly row: ListRow;
  /** Path of the row from the open folder. */
  readonly shownPath: string;
  readonly selected: boolean;
  readonly handlers: RowHandlers;
  readonly moves: Pick<ListMoves, "isCut" | "rowProps">;
}

/** The name of a row in the accessible names of its controls. */
function rowName({ kind, path }: ListRow): string {
  if (kind === "folder") {
    return `folder ${path}`;
  }
  return path;
}

/**
 * The name column of upstream `BuildListControl:GetRowValue`: a folder has the `>> ` prefix.
 */
function nameText(row: ListRow, shownPath: string): string {
  if (row.kind === "folder") {
    return `>> ${shownPath}`;
  }
  return shownPath;
}

/**
 * One saved build or folder: its name and its character. A click selects it, and a double click
 * opens it, as upstream `BuildListControl:OnSelClick`.
 */
function BuildRow({ row, shownPath, selected, handlers, moves }: BuildRowProps): JSX.Element {
  const { onKeyDown, ...dragProps } = moves.rowProps(row);
  return (
    <div
      role="option"
      aria-selected={selected}
      aria-label={rowName(row)}
      data-kind={row.kind}
      data-cut={moves.isCut(row)}
      tabIndex={0}
      {...dragProps}
      onKeyDown={onKeyDown}
      onFocus={() => {
        handlers.onSelect(row);
      }}
      onClick={() => {
        handlers.onSelect(row);
      }}
      onDoubleClick={() => {
        handlers.onOpen(row);
      }}
    >
      <span>{nameText(row, shownPath)}</span>
      <span>{row.build !== undefined && characterText(row.build)}</span>
    </div>
  );
}

export { BuildRow };
export type { RowAction, RowHandlers };
