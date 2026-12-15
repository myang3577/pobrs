import type { ReadDragData, SetDrag, SetListSource, WriteDragData } from "./set-drag";
import { readSetDrag, sourceOf, writeSetDrag } from "./set-drag";
import { useCallback, useEffect, useRef, useState } from "react";
import type { NamedSetSummary } from "../../../backend/types";

interface SetListActions {
  readonly source: SetListSource;
  readonly onSelect: (id: number) => void;
  readonly onActivate?: ((id: number) => void) | undefined;
  readonly onRename: (id: number) => void;
  readonly onDelete: (id: number) => void;
  readonly onDrop: (drag: SetDrag, target: number | undefined) => void;
}

interface SetListInput extends SetListActions {
  readonly sets: readonly NamedSetSummary[];
  readonly selected: number | undefined;
}

interface RowEvent {
  readonly target: EventTarget;
}

interface ActionEvent extends RowEvent {
  readonly preventDefault: () => void;
}

interface ShortcutEvent {
  readonly defaultPrevented: boolean;
  readonly key: string;
  readonly preventDefault: () => void;
}

interface DropEvent extends ActionEvent {
  readonly dataTransfer: ReadDragData;
}

interface ListEvents {
  readonly bindList: (element: Element | null) => void;
  readonly handleClick: (event: RowEvent) => void;
  readonly handleActivate: (event: RowEvent) => void;
  readonly handleKeyDown: (event: ShortcutEvent) => void;
  readonly handleDragStart: (event: RowEvent & { readonly dataTransfer: WriteDragData }) => void;
  readonly handleDragOver: (event: DropEvent) => void;
  readonly handleDrop: (event: DropEvent) => void;
}

const EMPTY_LIST = 0;
const FIRST_INDEX = 0;
const STEP = 1;
const LAST_OFFSET = -1;

function rowElement(target: EventTarget): HTMLElement | undefined {
  if (target instanceof Element) {
    return target.closest<HTMLElement>("[data-set-id]") ?? undefined;
  }
  return undefined;
}

function elementId(row: HTMLElement | undefined): number | undefined {
  const id = row?.dataset["setId"];
  if (id !== undefined) {
    return Number(id);
  }
  return undefined;
}

function rowId(target: EventTarget): number | undefined {
  return elementId(rowElement(target));
}

function focusRow(container: Element | undefined, id: number): void {
  const row = container?.querySelector<HTMLElement>(`[data-set-id="${id}"]`);
  row?.focus();
}

function wrappedIndex(count: number, current: number, delta: number): number {
  let base = current;
  if (base < FIRST_INDEX) {
    base = FIRST_INDEX;
    if (delta > FIRST_INDEX) {
      base = count - STEP;
    }
  }
  return (base + count + delta) % count;
}

const ARROW_DELTA: Readonly<Record<string, number | undefined>> = {
  ArrowDown: STEP,
  ArrowUp: LAST_OFFSET,
};

function arrowTarget(
  sets: readonly NamedSetSummary[],
  selected: number | undefined,
  key: string,
): number | undefined {
  const delta = ARROW_DELTA[key];
  if (typeof delta === "number") {
    const current = sets.findIndex((set) => set.id === selected);
    return sets[wrappedIndex(sets.length, current, delta)]?.id;
  }
  return undefined;
}

function moveTarget(
  sets: readonly NamedSetSummary[],
  selected: number | undefined,
  key: string,
): number | undefined {
  if (sets.length === EMPTY_LIST) {
    return undefined;
  }
  if (key === "Home") {
    return sets[FIRST_INDEX]?.id;
  }
  if (key === "End") {
    return sets.at(LAST_OFFSET)?.id;
  }
  return arrowTarget(sets, selected, key);
}

function runSelectedShortcut(
  event: ShortcutEvent,
  pane: Pick<SetListInput, "onDelete" | "onRename" | "selected">,
): void {
  if (event.defaultPrevented || pane.selected === undefined) {
    return;
  }
  const shortcuts: Readonly<Record<string, ((id: number) => void) | undefined>> = {
    Backspace: pane.onDelete,
    Delete: pane.onDelete,
    F2: pane.onRename,
  };
  const action = Object.hasOwn(shortcuts, event.key) && shortcuts[event.key];
  if (typeof action === "function") {
    event.preventDefault();
    action(pane.selected);
  }
}

function runKey(event: ShortcutEvent, actions: SetListInput, container: Element | undefined): void {
  const nextId = moveTarget(actions.sets, actions.selected, event.key);
  if (nextId !== undefined) {
    event.preventDefault();
    actions.onSelect(nextId);
    focusRow(container, nextId);
  } else if (
    event.key === "Enter" &&
    actions.onActivate !== undefined &&
    actions.selected !== undefined
  ) {
    event.preventDefault();
    actions.onActivate(actions.selected);
  } else {
    runSelectedShortcut(event, actions);
  }
}

function handleDragOver(event: DropEvent): void {
  if (sourceOf(event.dataTransfer) !== undefined) {
    event.preventDefault();
  }
}

function usePaneShortcuts(
  pane: Pick<SetListInput, "onDelete" | "onRename" | "selected">,
): (element: HTMLElement | null) => void {
  const [container, setContainer] = useState<HTMLElement>();
  const bindPane = useCallback((element: HTMLElement | null) => {
    setContainer(element ?? undefined);
  }, []);
  const latest = useRef(pane);
  useEffect(() => {
    latest.current = pane;
  }, [pane]);
  useEffect(() => {
    function onKeyDown(event: ShortcutEvent): void {
      runSelectedShortcut(event, latest.current);
    }
    container?.addEventListener("keydown", onKeyDown);
    return (): void => {
      container?.removeEventListener("keydown", onKeyDown);
    };
  }, [container]);
  return bindPane;
}

function useListBinding(selected: number | undefined): {
  readonly bindList: (element: Element | null) => void;
  readonly container: { readonly current: Element | undefined };
} {
  const container = useRef<Element>(undefined);
  const bindList = useCallback((element: Element | null) => {
    container.current = element ?? undefined;
  }, []);
  const initialSelected = useRef(selected);
  useEffect(() => {
    if (initialSelected.current !== undefined) {
      focusRow(container.current, initialSelected.current);
    }
  }, []);
  return { bindList, container };
}

function useSetList(actions: SetListInput): ListEvents {
  const { bindList, container } = useListBinding(actions.selected);
  const click = useCallback(
    ({ target }: RowEvent) => {
      const row = rowElement(target);
      const id = elementId(row);
      if (id !== undefined) {
        // WebKit does not move focus to a clicked button, so keyboard keys would miss the row.
        row?.focus();
        actions.onSelect(id);
      }
    },
    [actions],
  );
  const activate = useCallback(
    ({ target }: RowEvent) => {
      const id = rowId(target);
      if (id !== undefined) {
        actions.onActivate?.(id);
      }
    },
    [actions],
  );
  const keyDown = useCallback(
    (event: ShortcutEvent) => {
      runKey(event, actions, container.current);
    },
    [actions, container],
  );
  const dragStart = useCallback(
    ({ dataTransfer, target }: RowEvent & { readonly dataTransfer: WriteDragData }) => {
      const id = rowId(target);
      if (id !== undefined) {
        writeSetDrag(dataTransfer, actions.source, id);
      }
    },
    [actions.source],
  );
  const drop = useCallback(
    (event: DropEvent) => {
      const drag = readSetDrag(event.dataTransfer);
      if (drag !== undefined) {
        event.preventDefault();
        actions.onDrop(drag, rowId(event.target));
      }
    },
    [actions],
  );
  return {
    bindList,
    handleActivate: activate,
    handleClick: click,
    handleDragOver,
    handleDragStart: dragStart,
    handleDrop: drop,
    handleKeyDown: keyDown,
  };
}

export { usePaneShortcuts, useSetList };
export type { SetListActions };
