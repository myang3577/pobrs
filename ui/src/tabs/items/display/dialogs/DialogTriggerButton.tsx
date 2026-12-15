// Inline handlers are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { JSX, ReactNode } from "react";
import { useState } from "react";

interface DialogTriggerButtonProps {
  readonly label: string;
  readonly disabled: boolean;
  readonly renderDialog: (onClose: () => void) => ReactNode;
}

/** Button that opens a modal item dialog when clicked. */
function DialogTriggerButton({
  label,
  disabled,
  renderDialog,
}: DialogTriggerButtonProps): JSX.Element {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button
        type="button"
        disabled={disabled}
        onClick={() => {
          setOpen(true);
        }}
      >
        {label}
      </button>
      {open &&
        renderDialog(() => {
          setOpen(false);
        })}
    </>
  );
}

export { DialogTriggerButton };
