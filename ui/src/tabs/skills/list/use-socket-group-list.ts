// Mouse, keyboard, hover, and drag-and-drop interactions of the Socket Groups list.

import type { ReadDragData, WriteDragData } from "./group-drag";
import { hasSkillGroupDrag, readSkillGroupDrag, writeSkillGroupDrag } from "./group-drag";
import type { SkillGroupView } from "../../../backend/types";
import { formatSkillGroup } from "../controls/skill-group-clipboard";
import { useCallback } from "react";
import { writeClipboardText } from "../../../shared/clipboard";

const FIRST_INDEX = 0;
const INDEX_STEP = 1;
const MAIN_MOUSE_BUTTON = 0;

interface SocketGroupListActions {
  readonly groups: readonly SkillGroupView[];
  readonly selectedIndex: number | undefined;
  readonly onSelect: (index: number) => void;
  readonly onToggleGroup: (index: number) => void;
  readonly onSetMain: (mainSocketGroup: number) => void;
  readonly onToggleFullDps: (index: number) => void;
  readonly onRequestDelete: (index: number) => void;
  readonly onMoveGroup: (fromIndex: number, toIndex: number) => void;
  readonly onHover: (index: number | undefined) => void;
}

interface TargetEvent {
  readonly target: EventTarget;
}

interface ClickEvent extends TargetEvent {
  readonly ctrlKey: boolean;
  readonly metaKey: boolean;
  readonly preventDefault: () => void;
}

interface ContextEvent extends ClickEvent {
  readonly button: number;
}

interface KeyEvent extends TargetEvent {
  readonly key: string;
  readonly ctrlKey: boolean;
  readonly metaKey: boolean;
  readonly currentTarget: EventTarget;
  readonly preventDefault: () => void;
}

interface DragStartEvent extends TargetEvent {
  readonly dataTransfer: WriteDragData;
}

interface DropEvent extends TargetEvent {
  readonly dataTransfer: ReadDragData;
  readonly preventDefault: () => void;
}

interface SocketGroupListEvents {
  readonly handleClick: (event: ClickEvent) => void;
  readonly handleContextMenu: (event: ContextEvent) => void;
  readonly handleKeyDown: (event: KeyEvent) => void;
  readonly handleDragStart: (event: DragStartEvent) => void;
  readonly handleDragOver: (event: DropEvent) => void;
  readonly handleDrop: (event: DropEvent) => void;
  readonly handleMouseMove: (event: TargetEvent) => void;
  readonly handleMouseLeave: () => void;
}

function rowIndex(target: EventTarget): number | undefined {
  if (!(target instanceof Element)) {
    return undefined;
  }
  const raw = target.closest<HTMLElement>("[data-group-index]")?.dataset["groupIndex"];
  const parsed = Number(raw);
  if (raw !== undefined && Number.isSafeInteger(parsed) && parsed >= FIRST_INDEX) {
    return parsed;
  }
  return undefined;
}

function focusRow(container: EventTarget, index: number): void {
  if (container instanceof Element) {
    container.querySelector<HTMLElement>(`[data-group-index="${index}"]`)?.focus();
  }
}

function stepIndex(current: number | undefined, count: number, delta: number): number {
  const last = count - INDEX_STEP;
  if (current === undefined) {
    if (delta < FIRST_INDEX) {
      return last;
    }
    return FIRST_INDEX;
  }
  return (current + delta + count) % count;
}

function nextIndexForKey(
  key: string,
  current: number | undefined,
  count: number,
): number | undefined {
  if (count === FIRST_INDEX) {
    return undefined;
  }
  const targets: Readonly<Record<string, number>> = {
    ArrowDown: stepIndex(current, count, INDEX_STEP),
    ArrowUp: stepIndex(current, count, -INDEX_STEP),
    End: count - INDEX_STEP,
    Home: FIRST_INDEX,
  };
  return targets[key];
}

function handleDragOver(event: DropEvent): void {
  if (hasSkillGroupDrag(event.dataTransfer)) {
    event.preventDefault();
  }
}

function handleDragStart({ dataTransfer, target }: DragStartEvent): void {
  const index = rowIndex(target);
  if (index !== undefined) {
    writeSkillGroupDrag(dataTransfer, index);
  }
}

function runClick(event: ClickEvent, actions: SocketGroupListActions): void {
  const index = rowIndex(event.target);
  if (index === undefined) {
    return;
  }
  if (event.ctrlKey || event.metaKey) {
    event.preventDefault();
    actions.onToggleGroup(index);
    return;
  }
  actions.onSelect(index);
}

function runContextMenu(event: ContextEvent, actions: SocketGroupListActions): void {
  const index = rowIndex(event.target);
  if (index === undefined) {
    return;
  }
  event.preventDefault();
  if (event.button === MAIN_MOUSE_BUTTON) {
    actions.onToggleGroup(index);
  } else if (event.ctrlKey || event.metaKey) {
    actions.onToggleFullDps(index);
  } else {
    actions.onSetMain(index + INDEX_STEP);
  }
}

function runSelectionShortcut(
  event: KeyEvent,
  actions: SocketGroupListActions,
  index: number,
): void {
  const group = actions.groups[index];
  if (group === undefined) {
    return;
  }
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "c") {
    event.preventDefault();
    if (group.source === null) {
      void writeClipboardText(formatSkillGroup(group));
    }
  } else if (event.key === "Delete" || event.key === "Backspace") {
    event.preventDefault();
    actions.onRequestDelete(index);
  }
}

function runKeyDown(event: KeyEvent, actions: SocketGroupListActions): void {
  const current = rowIndex(event.target) ?? actions.selectedIndex;
  const moved = nextIndexForKey(event.key, current, actions.groups.length);
  if (moved !== undefined) {
    event.preventDefault();
    actions.onSelect(moved);
    focusRow(event.currentTarget, moved);
    return;
  }
  if (current !== undefined) {
    runSelectionShortcut(event, actions, current);
  }
}

function runDrop(event: DropEvent, actions: SocketGroupListActions): void {
  const fromIndex = readSkillGroupDrag(event.dataTransfer);
  if (fromIndex === undefined || actions.groups.length === FIRST_INDEX) {
    return;
  }
  event.preventDefault();
  const targetIndex = rowIndex(event.target) ?? actions.groups.length - INDEX_STEP;
  if (fromIndex !== targetIndex) {
    actions.onMoveGroup(fromIndex, targetIndex);
  }
}

function useSocketGroupList(actions: SocketGroupListActions): SocketGroupListEvents {
  const handleClick = useCallback(
    (event: ClickEvent) => {
      runClick(event, actions);
    },
    [actions],
  );
  const handleContextMenu = useCallback(
    (event: ContextEvent) => {
      runContextMenu(event, actions);
    },
    [actions],
  );
  const handleKeyDown = useCallback(
    (event: KeyEvent) => {
      runKeyDown(event, actions);
    },
    [actions],
  );
  const handleDrop = useCallback(
    (event: DropEvent) => {
      runDrop(event, actions);
    },
    [actions],
  );
  const handleMouseMove = useCallback(
    (event: TargetEvent) => {
      actions.onHover(rowIndex(event.target));
    },
    [actions],
  );
  const handleMouseLeave = useCallback(() => {
    const clear: number | undefined = undefined;
    actions.onHover(clear);
  }, [actions]);

  return {
    handleClick,
    handleContextMenu,
    handleDragOver,
    handleDragStart,
    handleDrop,
    handleKeyDown,
    handleMouseLeave,
    handleMouseMove,
  };
}

export { useSocketGroupList };
export type { SocketGroupListActions };
