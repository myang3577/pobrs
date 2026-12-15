// Inline handlers are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { JSX } from "react";

interface ModDialogFooterProps {
  readonly error: string;
  readonly primaryLabel: string;
  readonly primaryDisabled: boolean;
  readonly onSubmit: () => Promise<void>;
  readonly onClose: () => void;
  readonly secondaryLabel?: string;
  readonly secondaryDisabled?: boolean;
  readonly onSecondary?: () => Promise<void>;
}

/** Shared error alert and action button bar for item modification dialogs. */
function ModDialogFooter({
  error,
  primaryLabel,
  primaryDisabled,
  onSubmit,
  onClose,
  secondaryLabel,
  secondaryDisabled,
  onSecondary,
}: ModDialogFooterProps): JSX.Element {
  return (
    <>
      {error !== "" && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      <div className="modal-actions">
        <button
          type="button"
          disabled={primaryDisabled}
          onClick={() => {
            void onSubmit();
          }}
        >
          {primaryLabel}
        </button>
        {secondaryLabel !== undefined && onSecondary !== undefined && (
          <button
            type="button"
            disabled={secondaryDisabled}
            onClick={() => {
              void onSecondary();
            }}
          >
            {secondaryLabel}
          </button>
        )}
        <button type="button" onClick={onClose}>
          Cancel
        </button>
      </div>
    </>
  );
}

export { ModDialogFooter };
