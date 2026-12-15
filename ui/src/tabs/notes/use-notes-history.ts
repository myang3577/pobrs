// Indexes, zero, and one read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { NotesText } from "./notes-edit";
import { useState } from "react";

/** Undo states of upstream `UndoHandler`: the current state and 100 before it. */
const MAX_STATES = 101;

interface History {
  readonly states: readonly NotesText[];
  /** The state that the notes show. */
  readonly index: number;
}

interface NotesHistory {
  /** Adds the state after a change of the notes. It drops the states that Redo would restore. */
  readonly record: (state: NotesText) => void;
  /** The state that Undo or Redo restores. `undefined` when there is none. */
  readonly undo: () => NotesText | undefined;
  readonly redo: () => NotesText | undefined;
}

function start(text: string): History {
  return { index: 0, states: [{ caret: text.length, text }] };
}

/**
 * The undo history of the notes editor, as upstream `EditControl` has one: each change is a state.
 * A change that comes from outside the editor, such as an undo of the build, starts a new history.
 */
function useNotesHistory(text: string): NotesHistory {
  const [history, setHistory] = useState(() => start(text));
  let current = history;
  if (history.states[history.index]?.text !== text) {
    current = start(text);
    setHistory(current);
  }

  function move(step: number): NotesText | undefined {
    const index = current.index + step;
    const state = current.states[index];
    if (state !== undefined) {
      setHistory({ index, states: current.states });
    }
    return state;
  }

  return {
    record: (state) => {
      const states = [...current.states.slice(0, current.index + 1), state].slice(-MAX_STATES);
      setHistory({ index: states.length - 1, states });
    },
    redo: () => move(1),
    undo: () => move(-1),
  };
}

export { useNotesHistory };
export type { NotesHistory };
