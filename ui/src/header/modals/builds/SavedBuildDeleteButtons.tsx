import type { JSX, RefObject } from "react";
import { useEffect, useRef } from "react";

interface SavedBuildDeleteButtonsProps {
  readonly name: string;
  readonly busy: boolean;
  readonly confirming: boolean;
  readonly onRequest: () => void;
  readonly onConfirm: () => void;
  readonly onCancel: () => void;
}

/** Whether the focused element left the document, for example because its button unmounted. */
function focusLost(): boolean {
  return document.activeElement === null || document.activeElement === document.body;
}

/**
 * Moves the focus to Cancel when the confirmation opens, and back to Delete when it closes, so
 * the focus does not fall to the page when the buttons replace each other.
 */
function useSwapFocus(
  confirming: boolean,
): readonly [RefObject<HTMLButtonElement | null>, RefObject<HTMLButtonElement | null>] {
  const deleteRef = useRef<HTMLButtonElement>(null);
  const cancelRef = useRef<HTMLButtonElement>(null);
  const wasConfirming = useRef(confirming);
  useEffect(() => {
    if (confirming === wasConfirming.current) {
      return;
    }
    wasConfirming.current = confirming;
    if (confirming) {
      cancelRef.current?.focus();
    } else if (focusLost()) {
      deleteRef.current?.focus();
    }
  }, [confirming]);
  return [deleteRef, cancelRef];
}

/** Delete button of a saved build, and the Confirm delete and Cancel buttons after it. */
function SavedBuildDeleteButtons({
  name,
  busy,
  confirming,
  onRequest,
  onConfirm,
  onCancel,
}: SavedBuildDeleteButtonsProps): JSX.Element {
  const [deleteRef, cancelRef] = useSwapFocus(confirming);
  if (!confirming) {
    return (
      <button
        ref={deleteRef}
        type="button"
        aria-label={`Delete ${name}`}
        disabled={busy}
        onClick={onRequest}
      >
        Delete
      </button>
    );
  }
  return (
    <>
      <button
        type="button"
        aria-label={`Confirm delete ${name}`}
        disabled={busy}
        onClick={onConfirm}
      >
        Confirm delete
      </button>
      <button ref={cancelRef} type="button" aria-label={`Cancel delete ${name}`} onClick={onCancel}>
        Cancel
      </button>
    </>
  );
}

export { SavedBuildDeleteButtons };
