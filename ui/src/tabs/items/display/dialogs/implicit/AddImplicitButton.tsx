// Inline handlers are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import { AddImplicitDialog } from "./AddImplicitDialog";
import type { AddImplicitRequest } from "../../../../../backend/types";
import { DialogTriggerButton } from "../DialogTriggerButton";
import type { JSX } from "react";

interface AddImplicitButtonProps {
  readonly itemId: number;
  readonly loaded: boolean;
  readonly disabled: boolean;
  readonly onAddImplicit: (itemId: number, request: AddImplicitRequest) => Promise<boolean>;
}

/** Upstream PoE 1 "Add Implicit..." button (`ItemsTab.lua:603-611`). */
function AddImplicitButton({
  itemId,
  loaded,
  disabled,
  onAddImplicit,
}: AddImplicitButtonProps): JSX.Element {
  return (
    <DialogTriggerButton
      label="Add Implicit..."
      disabled={disabled || !loaded}
      renderDialog={(onClose) => (
        <AddImplicitDialog
          itemId={itemId}
          disabled={disabled}
          onApply={async (request) => onAddImplicit(itemId, request)}
          onClose={onClose}
        />
      )}
    />
  );
}

export { AddImplicitButton };
