// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { FocusEvent, JSX } from "react";
import { useEffect, useRef, useState } from "react";

interface NewBuildButtonProps {
  readonly needsConfirm: boolean;
  readonly onNewBuild: () => void;
}

/** Two-step New Build button when an active build exists so edits are not wiped in one click. */
function NewBuildButton({ needsConfirm, onNewBuild }: NewBuildButtonProps): JSX.Element {
  const [confirming, setConfirming] = useState(false);
  const groupRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    function onKeyDown(event: KeyboardEvent): void {
      if (confirming && event.key === "Escape") {
        setConfirming(false);
      }
    }
    if (confirming) {
      document.addEventListener("keydown", onKeyDown);
    }
    return (): void => {
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [confirming]);

  function handleBlur(event: FocusEvent<HTMLButtonElement>): void {
    const inside =
      event.relatedTarget instanceof Node &&
      (groupRef.current?.contains(event.relatedTarget) ?? false);
    if (!inside) {
      setConfirming(false);
    }
  }

  if (!confirming) {
    return (
      <button
        type="button"
        onClick={() => {
          if (needsConfirm) {
            setConfirming(true);
          } else {
            onNewBuild();
          }
        }}
      >
        New Build
      </button>
    );
  }
  return (
    <div ref={groupRef} role="group" aria-label="Confirm new build" className="confirm-new-group">
      <button
        type="button"
        className="danger"
        onBlur={handleBlur}
        onClick={() => {
          setConfirming(false);
          onNewBuild();
        }}
      >
        Confirm new?
      </button>
      <button
        type="button"
        onBlur={handleBlur}
        onClick={() => {
          setConfirming(false);
        }}
      >
        Cancel
      </button>
    </div>
  );
}

export { NewBuildButton };
