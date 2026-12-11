// Props, DOM nodes, and events are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { useEffect, useEffectEvent } from "react";

/** True when an open dialog already handles this Escape key press. */
function isHandledByDialog(event: KeyboardEvent): boolean {
  if (event.defaultPrevented) {
    return true;
  }
  let origin = document.activeElement;
  if (event.target instanceof Element) {
    origin = event.target;
  }
  if (origin === null) {
    return false;
  }
  return origin.closest('[role="dialog"]') !== null;
}

/** Calls `onClose` on Escape, unless a dialog handles the key. */
function useEscapeClose(onClose: () => void): void {
  const onKeyDown = useEffectEvent((event: KeyboardEvent): void => {
    if (event.key === "Escape" && !isHandledByDialog(event)) {
      onClose();
    }
  });
  useEffect(() => {
    document.addEventListener("keydown", onKeyDown);
    return (): void => {
      document.removeEventListener("keydown", onKeyDown);
    };
  }, []);
}

export { useEscapeClose };
