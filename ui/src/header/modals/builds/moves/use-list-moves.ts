// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { DragEvent, HTMLAttributes, KeyboardEvent as ReactKeyboardEvent } from "react";
import { canMoveTo, destinationPath } from "./move-rules";
import { useEffect, useRef, useState } from "react";
import type { ListRow } from "../list-rules";
import type { RowHandlers } from "../list/BuildRow";
import type { SavedBuildList } from "../../../../backend/types";
import type { SavedBuilds } from "../../../../state/saved-builds/use-saved-builds";
import type { SavedList } from "../use-saved-list";
import { folderOf } from "../list-rules";
import { isTextEditing } from "../../../../state/use-history-shortcuts";

type ClipboardMode = "copy" | "cut";

/** A copied or cut entry that waits for a paste. */
interface Clipboard {
  readonly mode: ClipboardMode;
  readonly row: ListRow;
}

/** The modes of Ctrl+C and Ctrl+X. */
const CLIPBOARD_KEYS: ReadonlyMap<string, ClipboardMode> = new Map([
  ["c", "copy"],
  ["x", "cut"],
]);

const MOVED_WORDS: Readonly<Record<ClipboardMode, string>> = { copy: "copied", cut: "moved" };

interface ListMovesContext {
  readonly list: SavedBuildList;
  /** The open folder, where a paste goes. */
  readonly folder: string;
  readonly savedBuilds: Pick<SavedBuilds, "copy" | "rename">;
  readonly saved: Pick<SavedList, "change" | "showError">;
  readonly handlers: RowHandlers;
  /** Starts a new build: Ctrl+N. Absent where the list cannot start one. */
  readonly onNewBuild?: (() => void) | undefined;
}

interface ListMoves {
  /** Whether the row is cut and waits for a paste. */
  readonly isCut: (row: ListRow) => boolean;
  /** The keys and the drag and drop of a row. */
  readonly rowProps: (row: ListRow) => HTMLAttributes<HTMLDivElement>;
  /** The drop of an entry on a folder of the folder path. */
  readonly folderDropProps: (folder: string) => HTMLAttributes<HTMLElement>;
}

function isCommand(event: KeyboardEvent | ReactKeyboardEvent): boolean {
  return (event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey;
}

/** Focuses, and so selects, the row after or before `row`, as the arrow keys of upstream lists. */
function focusSibling(row: Element, next: boolean): void {
  let sibling = row.previousElementSibling;
  if (next) {
    sibling = row.nextElementSibling;
  }
  if (sibling instanceof HTMLElement) {
    sibling.focus();
  }
}

/** Runs a key of a selected row, as upstream `BuildListControl`. Returns whether it used it. */
function rowKey(
  event: ReactKeyboardEvent,
  row: ListRow,
  handlers: RowHandlers & { readonly onClipboard: (clipboard: Clipboard) => void },
): boolean {
  const mode = CLIPBOARD_KEYS.get(event.key.toLowerCase());
  if (mode !== undefined && isCommand(event)) {
    handlers.onClipboard({ mode, row });
  } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
    focusSibling(event.currentTarget, event.key === "ArrowDown");
  } else if (event.key === "F2") {
    handlers.onAction(row, "rename");
  } else if (event.key === "Delete") {
    handlers.onAction(row, "delete");
  } else if (event.key === "Enter") {
    handlers.onOpen(row);
  } else {
    return false;
  }
  return true;
}

/** Copies or moves an entry to `folder`, where it gets a free name. */
function moveEntry(context: ListMovesContext, { mode, row }: Clipboard, folder: string): void {
  const { list, savedBuilds, saved } = context;
  const to = destinationPath(list, row, folder);
  void saved.change(async () => {
    if (mode === "copy") {
      return savedBuilds.copy(row.kind, row.path, to);
    }
    return savedBuilds.rename(row.kind, row.path, to);
  });
}

/** The paste of upstream `listMode:OnFrame` into the open folder. */
function paste(context: ListMovesContext, clipboard: Clipboard): void {
  const { folder, saved, handlers } = context;
  const { mode, row } = clipboard;
  if (folderOf(row.path) === folder) {
    // As upstream, a copy into its own folder asks for a new name. A cut stays.
    if (mode === "copy") {
      handlers.onAction(row, "copy");
    }
  } else if (canMoveTo(row, folder)) {
    moveEntry(context, clipboard, folder);
  } else {
    saved.showError(`A folder cannot be ${MOVED_WORDS[mode]} into itself.`);
  }
}

interface ListKeyState {
  readonly context: ListMovesContext;
  /** Takes the clipboard: it is empty after a paste. */
  readonly take: () => Clipboard | undefined;
}

/** Runs Ctrl+N or Ctrl+V of the list. Returns whether it used the key. */
function listKey(event: KeyboardEvent, { context, take }: ListKeyState): boolean {
  const key = event.key.toLowerCase();
  if (key === "n" && context.onNewBuild !== undefined) {
    context.onNewBuild();
    return true;
  }
  if (key !== "v" || isTextEditing(event.target)) {
    return false;
  }
  const clipboard = take();
  if (clipboard !== undefined) {
    paste(context, clipboard);
  }
  return clipboard !== undefined;
}

/** Ctrl+V pastes and Ctrl+N starts a new build while the list is open. */
function useListKeys(state: ListKeyState): void {
  const ref = useRef(state);
  useEffect(() => {
    ref.current = state;
  });
  useEffect(() => {
    function onKeyDown(event: KeyboardEvent): void {
      if (isCommand(event) && listKey(event, ref.current)) {
        event.preventDefault();
      }
    }
    document.addEventListener("keydown", onKeyDown);
    return (): void => {
      document.removeEventListener("keydown", onKeyDown);
    };
  }, []);
}

/** The drag and drop of upstream `BuildListControl:ReceiveDrag`: a move into a folder. */
function useDrag(context: ListMovesContext): {
  readonly dropProps: ListMoves["folderDropProps"];
  readonly dragProps: (row: ListRow) => HTMLAttributes<HTMLDivElement>;
} {
  const [dragged, setDragged] = useState<ListRow>();
  return {
    dragProps: (row) => ({
      draggable: true,
      onDragEnd: () => {
        setDragged(undefined);
      },
      onDragStart: (event: DragEvent) => {
        event.dataTransfer.setData("text/plain", row.path);
        setDragged(row);
      },
    }),
    dropProps: (folder) => ({
      onDragOver: (event: DragEvent) => {
        if (dragged !== undefined && canMoveTo(dragged, folder)) {
          event.preventDefault();
        }
      },
      onDrop: (event: DragEvent) => {
        event.preventDefault();
        setDragged(undefined);
        if (dragged !== undefined && canMoveTo(dragged, folder)) {
          moveEntry(context, { mode: "cut", row: dragged }, folder);
        }
      },
    }),
  };
}

/** The copy, cut, paste, and drag and drop of the saved build list. */
function useListMoves(context: ListMovesContext): ListMoves {
  const [clipboard, setClipboard] = useState<Clipboard>();
  const { dragProps, dropProps } = useDrag(context);
  useListKeys({
    context,
    take: () => {
      setClipboard(undefined);
      return clipboard;
    },
  });
  const keyHandlers = { ...context.handlers, onClipboard: setClipboard };
  return {
    folderDropProps: dropProps,
    isCut: (row) =>
      clipboard?.mode === "cut" &&
      clipboard.row.kind === row.kind &&
      clipboard.row.path === row.path,
    rowProps: (row) => ({
      ...dragProps(row),
      ...(row.kind === "folder" && dropProps(row.path)),
      onKeyDown: (event: ReactKeyboardEvent) => {
        if (event.target === event.currentTarget && rowKey(event, row, keyHandlers)) {
          event.preventDefault();
        }
      },
    }),
  };
}

export { focusSibling, useListMoves };
export type { ListMoves };
