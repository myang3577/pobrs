// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, LoadoutEdit, NamedLoadout } from "../../../backend/types";
import { CustomLoadoutDialog } from "./CustomLoadoutDialog";
import { DeleteLoadoutDialog } from "./DeleteLoadoutDialog";
import type { JSX } from "react";
import { LoadoutNameDialog } from "./LoadoutNameDialog";

type LoadoutSubDialogKind = "copy" | "custom" | "delete" | "new" | "rename";

interface LoadoutSubDialogProps {
  readonly kind: LoadoutSubDialogKind;
  readonly build: BuildView;
  readonly selected: NamedLoadout | undefined;
  readonly existingNames: ReadonlySet<string>;
  readonly busy: boolean;
  readonly error: string | undefined;
  /** Applies `edit` and, on success, selects `nextSelectedName` or, without it, nothing. */
  readonly onRunEdit: (edit: LoadoutEdit, nextSelectedName?: string) => Promise<void>;
  readonly onCancel: () => void;
}

function renderSelectedDialog(
  props: Omit<LoadoutSubDialogProps, "build" | "selected"> & { readonly selected: NamedLoadout },
): JSX.Element {
  const { kind, selected, existingNames, busy, error, onRunEdit, onCancel } = props;
  if (kind === "rename") {
    return (
      <LoadoutNameDialog
        title="Rename Loadout"
        defaultName={selected.name}
        existingNames={existingNames}
        busy={busy}
        error={error}
        onSave={async (newName) =>
          onRunEdit({ kind: "rename", loadout_name: selected.name, new_name: newName }, newName)
        }
        onCancel={onCancel}
      />
    );
  }
  if (kind === "copy") {
    return (
      <LoadoutNameDialog
        title="Copy Loadout"
        defaultName={selected.name}
        existingNames={existingNames}
        busy={busy}
        error={error}
        onSave={async (newName) =>
          onRunEdit({ kind: "copy", new_name: newName, source_name: selected.name }, selected.name)
        }
        onCancel={onCancel}
      />
    );
  }
  return (
    <DeleteLoadoutDialog
      loadoutName={selected.name}
      busy={busy}
      error={error}
      onConfirm={async () => onRunEdit({ kind: "delete", loadout_name: selected.name })}
      onCancel={onCancel}
    />
  );
}

/** Renders the active sub-dialog of `Manage Loadouts`. */
function LoadoutSubDialog(props: LoadoutSubDialogProps): JSX.Element | undefined {
  const { kind, build, selected, existingNames, busy, error, onRunEdit, onCancel } = props;
  if (kind === "new") {
    return (
      <LoadoutNameDialog
        title="New Loadout"
        defaultName="New Loadout"
        existingNames={existingNames}
        busy={busy}
        error={error}
        onSave={async (name) => onRunEdit({ kind: "new", name }, selected?.name)}
        onCancel={onCancel}
      />
    );
  }
  if (kind === "custom") {
    return (
      <CustomLoadoutDialog
        build={build}
        source={selected}
        existingNames={existingNames}
        busy={busy}
        error={error}
        onSave={async (edit) => onRunEdit(edit, selected?.name)}
        onCancel={onCancel}
      />
    );
  }
  if (selected === undefined) {
    return undefined;
  }
  return renderSelectedDialog({ ...props, selected });
}

export { LoadoutSubDialog };
export type { LoadoutSubDialogKind };
