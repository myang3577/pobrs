// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { JSX } from "react";
import { useState } from "react";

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
