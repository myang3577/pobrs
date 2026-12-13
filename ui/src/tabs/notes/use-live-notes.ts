// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import { useRef, useState } from "react";
import type { BuildEdits } from "../../state/edits/use-build-edits";
import type { TabDrafts } from "../../state/use-tab-drafts";

interface LiveNotesOptions {
  /** The notes of the build. */
  readonly saved: string;
  /** Keeps the text until the build has it. */
  readonly slot: TabDrafts["notes"];
  /** The build generation. A text of another build is stale. */
  readonly scope: string;
  readonly onSave: BuildEdits["handleSaveNotes"];
}

/**
 * The text of the notes. A change becomes part of the build at once. While one change is on its
 * way to the backend, the changes after it wait together as one.
 */
function useLiveNotes({
  saved,
  slot,
  scope,
  onSave,
}: LiveNotesOptions): readonly [string, (text: string) => void] {
  const [text, setText] = useState(() => slot.read(scope) ?? saved);
  const [seen, setSeen] = useState(saved);
  const waitingRef = useRef(false);
  if (seen !== saved) {
    setSeen(saved);
    // The answer to an older change does not replace newer text. An undo does.
    if (!slot.has(scope)) {
      setText(saved);
    }
  }

  async function send(): Promise<void> {
    let sent = saved;
    const stored = await onSave(() => {
      waitingRef.current = false;
      sent = slot.read(scope) ?? sent;
      return sent;
    });
    // The send does not read the text when a load replaced the build first.
    waitingRef.current = false;
    if (stored && slot.read(scope) === sent) {
      slot.clear();
    }
  }

  function change(next: string): void {
    setText(next);
    slot.write(scope, next);
    if (!waitingRef.current) {
      waitingRef.current = true;
      void send();
    }
  }

  return [text, change];
}

export { useLiveNotes };
