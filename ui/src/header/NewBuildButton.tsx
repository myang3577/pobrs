// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX, RefObject } from "react";
import { useEffect, useRef, useState } from "react";

interface NewBuildButtonProps {
  readonly needsConfirm: boolean;
  readonly onNewBuild: () => void;
}

interface ConfirmFocusOptions {
  readonly confirming: boolean;
  readonly confirmRef: RefObject<HTMLButtonElement | null>;
  readonly triggerRef: RefObject<HTMLButtonElement | null>;
  readonly restoreFocusRef: RefObject<boolean>;
}

function useConfirmFocus({
  confirming,
  confirmRef,
  triggerRef,
  restoreFocusRef,
}: ConfirmFocusOptions): void {
  useEffect(() => {
    if (confirming) {
      confirmRef.current?.focus();
    } else if (restoreFocusRef.current) {
      restoreFocusRef.current = false;
      triggerRef.current?.focus();
    }
  }, [confirmRef, confirming, restoreFocusRef, triggerRef]);
}

interface ConfirmDismissalOptions {
  readonly confirming: boolean;
  readonly groupRef: RefObject<HTMLDivElement | null>;
  readonly onEscape: () => void;
  readonly onOutside: () => void;
}

function useConfirmDismissal({
  confirming,
  groupRef,
  onEscape,
  onOutside,
}: ConfirmDismissalOptions): void {
  useEffect(() => {
    function onKeyDown(event: KeyboardEvent): void {
      if (event.key === "Escape") {
        onEscape();
      }
    }
    function onOutsideEvent(event: Event): void {
      const inside =
        event.target instanceof Node && (groupRef.current?.contains(event.target) ?? false);
      if (!inside) {
        onOutside();
      }
    }
    if (confirming) {
      document.addEventListener("keydown", onKeyDown);
      document.addEventListener("pointerdown", onOutsideEvent);
      document.addEventListener("focusin", onOutsideEvent);
    }
    return (): void => {
      document.removeEventListener("keydown", onKeyDown);
      document.removeEventListener("pointerdown", onOutsideEvent);
      document.removeEventListener("focusin", onOutsideEvent);
    };
  }, [confirming, groupRef, onEscape, onOutside]);
}

/** Two-step New Build button when an active build exists so edits are not wiped in one click. */
function NewBuildButton({ needsConfirm, onNewBuild }: NewBuildButtonProps): JSX.Element {
  const [confirming, setConfirming] = useState(false);
  const groupRef = useRef<HTMLDivElement>(null);
  const confirmRef = useRef<HTMLButtonElement>(null);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const restoreFocusRef = useRef(false);

  useConfirmFocus({ confirmRef, confirming, restoreFocusRef, triggerRef });
  useConfirmDismissal({
    confirming,
    groupRef,
    onEscape: () => {
      restoreFocusRef.current = true;
      setConfirming(false);
    },
    onOutside: () => {
      setConfirming(false);
    },
  });

  if (!confirming) {
    return (
      <button
        ref={triggerRef}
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
        ref={confirmRef}
        type="button"
        className="danger"
        onClick={() => {
          restoreFocusRef.current = true;
          setConfirming(false);
          onNewBuild();
        }}
      >
        Confirm new?
      </button>
      <button
        type="button"
        onClick={() => {
          restoreFocusRef.current = true;
          setConfirming(false);
        }}
      >
        Cancel
      </button>
    </div>
  );
}

export { NewBuildButton };
