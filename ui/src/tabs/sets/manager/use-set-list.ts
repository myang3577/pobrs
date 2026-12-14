import type { ReadDragData, SetDrag, SetListSource, WriteDragData } from "./set-drag";
import { readSetDrag, sourceOf, writeSetDrag } from "./set-drag";
import { useCallback } from "react";

interface SetListActions {
  readonly source: SetListSource;
  readonly onSelect: (id: number) => void;
  readonly onActivate?: ((id: number) => void) | undefined;
  readonly onRename: (id: number) => void;
  readonly onDelete: (id: number) => void;
  readonly onDrop: (drag: SetDrag, target: number | undefined) => void;
}

interface RowEvent {
  readonly target: EventTarget;
}

interface ActionEvent extends RowEvent {
  readonly preventDefault: () => void;
}

interface DropEvent extends ActionEvent {
  readonly dataTransfer: ReadDragData;
}

interface ListEvents {
  readonly handleClick: (event: RowEvent) => void;
  readonly handleActivate: (event: RowEvent) => void;
  readonly handleKeyDown: (event: ActionEvent & { readonly key: string }) => void;
  readonly handleDragStart: (event: RowEvent & { readonly dataTransfer: WriteDragData }) => void;
  readonly handleDragOver: (event: DropEvent) => void;
  readonly handleDrop: (event: DropEvent) => void;
}

function rowId(target: EventTarget): number | undefined {
  if (target instanceof Element) {
    const id = target.closest<HTMLElement>("[data-set-id]")?.dataset["setId"];
    if (id !== undefined) {
      return Number(id);
    }
  }
  return undefined;
}

function runKey(
  event: ActionEvent & { readonly key: string },
  actions: SetListActions,
  id: number,
): void {
  if (event.key === "Enter" && actions.onActivate !== undefined) {
    event.preventDefault();
    actions.onSelect(id);
    actions.onActivate(id);
    return;
  }
  const shortcuts: Readonly<Record<string, ((id: number) => void) | undefined>> = {
    Delete: actions.onDelete,
    F2: actions.onRename,
  };
  const action = Object.hasOwn(shortcuts, event.key) && shortcuts[event.key];
  if (typeof action === "function") {
    event.preventDefault();
    action(id);
  }
}

function handleDragOver(event: DropEvent): void {
  if (sourceOf(event.dataTransfer) !== undefined) {
    event.preventDefault();
  }
}

function useSetList(actions: SetListActions): ListEvents {
  const click = useCallback(
    ({ target }: RowEvent) => {
      const id = rowId(target);
      if (id !== undefined) {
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
    (event: ActionEvent & { readonly key: string }) => {
      const id = rowId(event.target);
      if (id !== undefined) {
        runKey(event, actions, id);
      }
    },
    [actions],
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
    handleActivate: activate,
    handleClick: click,
    handleDragOver,
    handleDragStart: dragStart,
    handleDrop: drop,
    handleKeyDown: keyDown,
  };
}

export { useSetList };
export type { SetListActions };
