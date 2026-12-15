// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { KeyboardEvent, RefObject } from "react";
import {
  applyVisibleEdit,
  findEdit,
  replaceRange,
  textRange,
  visibleIndex,
  visibleText,
} from "./notes-edit";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { NotesHistory } from "./use-notes-history";
import type { NotesText } from "./notes-edit";
import { colorSelection } from "./color-codes";
import { historyKey } from "../../state/use-history-shortcuts";
import { useNotesHistory } from "./use-notes-history";

/** The text that the text area has: with the color codes, or without them. */
function shownText(text: string, showCodes: boolean): string {
  if (showCodes) {
    return text;
  }
  return visibleText(text);
}

/** The caret of a state in the text that the text area has. */
function shownCaret(state: NotesText, showCodes: boolean): number {
  if (showCodes) {
    return state.caret;
  }
  return visibleIndex(state.text, state.caret);
}

/** The part of the text with its codes that the selection of the text area covers. */
function selectedRange(
  text: string,
  area: HTMLTextAreaElement,
  showCodes: boolean,
): readonly [number, number] {
  if (showCodes) {
    return [area.selectionStart, area.selectionEnd];
  }
  return textRange(text, area.selectionStart, area.selectionEnd);
}

/** The notes after the user changed the text of the text area. */
function editedText(text: string, area: HTMLTextAreaElement, showCodes: boolean): NotesText {
  if (showCodes) {
    return { caret: area.selectionEnd, text: area.value };
  }
  return applyVisibleEdit(text, findEdit(visibleText(text), area.value, area.selectionEnd));
}

/** The notes after a color button, like upstream `SetColor`. */
function coloredText(text: string, range: readonly [number, number], code: string): NotesText {
  const selected = text.slice(...range);
  return replaceRange(text, range, colorSelection(selected, code));
}

/** The state that Undo or Redo restores. */
function historyStep(history: NotesHistory, key: "undo" | "redo"): NotesText | undefined {
  if (key === "undo") {
    return history.undo();
  }
  return history.redo();
}

interface AreaCaret {
  readonly areaRef: RefObject<HTMLTextAreaElement | null>;
  /** Focuses the text area and puts the caret there after the next render. */
  readonly moveCaret: (at: number) => void;
}

/** The text area of the notes, which has the focus when the tab opens, as in upstream. */
function useAreaCaret(): AreaCaret {
  const areaRef = useRef<HTMLTextAreaElement>(null);
  const [caret, setCaret] = useState<{ readonly at: number }>();
  useLayoutEffect(() => {
    if (caret !== undefined) {
      areaRef.current?.focus();
      areaRef.current?.setSelectionRange(caret.at, caret.at);
    }
  }, [caret]);
  useEffect(() => {
    areaRef.current?.focus();
  }, []);
  return {
    areaRef,
    moveCaret: (at) => {
      setCaret({ at });
    },
  };
}

interface NotesEditingOptions {
  readonly text: string;
  readonly onChange: (text: string) => void;
  readonly showCodes: boolean;
}

interface NotesEditing {
  readonly areaRef: RefObject<HTMLTextAreaElement | null>;
  /** The text of the text area. */
  readonly shown: string;
  /** Colors the selected text, or puts the code at the caret. */
  readonly handleColor: (code: string) => void;
  /** Takes a change that the user made in the text area. */
  readonly handleEdit: (area: HTMLTextAreaElement) => void;
  /** Undo and Redo of the notes with the keys of upstream. */
  readonly handleKeyDown: (event: KeyboardEvent<HTMLTextAreaElement>) => void;
}

/**
 * The edits of the notes. When the color codes are hidden, the text area has the text without
 * them, and each edit goes to the text with them. As upstream, the notes have their own undo.
 */
function useNotesEditing({ text, onChange, showCodes }: NotesEditingOptions): NotesEditing {
  const history = useNotesHistory(text);
  const { areaRef, moveCaret } = useAreaCaret();

  /** Makes a state of the notes the current one. A text area that shows it keeps its caret. */
  function show(state: NotesText, area?: HTMLTextAreaElement): void {
    onChange(state.text);
    const at = shownCaret(state, showCodes);
    if (shownText(state.text, showCodes) !== area?.value || at !== area.selectionEnd) {
      moveCaret(at);
    }
  }

  function change(state: NotesText, area?: HTMLTextAreaElement): void {
    history.record(state);
    show(state, area);
  }

  return {
    areaRef,
    handleColor: (code) => {
      const area = areaRef.current;
      if (area !== null) {
        change(coloredText(text, selectedRange(text, area, showCodes), code));
      }
    },
    handleEdit: (area) => {
      change(editedText(text, area, showCodes), area);
    },
    handleKeyDown: (event) => {
      const key = historyKey(event.nativeEvent);
      if (key === undefined) {
        return;
      }
      event.preventDefault();
      const state = historyStep(history, key);
      if (state !== undefined) {
        show(state);
      }
    },
    shown: shownText(text, showCodes),
  };
}

export { useNotesEditing };
