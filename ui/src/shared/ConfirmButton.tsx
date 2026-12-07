// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// DOM keyboard events are mutable browser types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { useEffect, useState } from "react";
import type { JSX } from "react";

interface ConfirmButtonProps {
  /** Text of the first button, for example `Reset Tree`. */
  readonly label: string;
  /** Accessible name of the first button. Defaults to `label`. */
  readonly ariaLabel?: string | undefined;
  /** Text of the confirm button, for example `Confirm Reset?`. */
  readonly confirmLabel: string;
  /** Accessible name of the confirm button. Defaults to `confirmLabel`. */
  readonly confirmAriaLabel?: string | undefined;
  /** Short note next to the confirm step, for example how to undo. */
  readonly hint?: string | undefined;
  /** Whether the action asks first. `false` runs it on the first click. */
  readonly needsConfirm?: boolean | undefined;
  readonly disabled?: boolean | undefined;
  readonly onConfirm: () => void;
}

/**
 * A button that asks for an inline confirm step before it runs a destructive action. It does not
 * use `window.confirm`, so desktop and browser tests see the same controls.
 */
function ConfirmButton(props: ConfirmButtonProps): JSX.Element {
  const { label, confirmLabel, hint, needsConfirm = true, onConfirm } = props;
  const [asking, setAsking] = useState(false);
  if (asking && props.disabled === true) {
    setAsking(false);
  }
  useEffect(() => {
    if (!asking) {
      return (): void => {
        // No Escape listener when confirmation is not armed.
      };
    }
    function onKeyDown(event: KeyboardEvent): void {
      if (event.key === "Escape") {
        setAsking(false);
      }
    }
    document.addEventListener("keydown", onKeyDown);
    return (): void => {
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [asking]);
  if (!asking) {
    return (
      <button
        type="button"
        aria-label={props.ariaLabel ?? label}
        disabled={props.disabled}
        onClick={() => {
          if (needsConfirm) {
            setAsking(true);
          } else {
            onConfirm();
          }
        }}
      >
        {label}
      </button>
    );
  }
  return (
    <span className="confirm-inline">
      <button
        type="button"
        className="confirm-danger"
        aria-label={props.confirmAriaLabel ?? confirmLabel}
        disabled={props.disabled}
        onClick={() => {
          setAsking(false);
          onConfirm();
        }}
      >
        {confirmLabel}
      </button>
      <button
        type="button"
        onClick={() => {
          setAsking(false);
        }}
      >
        Cancel
      </button>
      {hint !== undefined && <span className="muted">{hint}</span>}
    </span>
  );
}

export { ConfirmButton };
