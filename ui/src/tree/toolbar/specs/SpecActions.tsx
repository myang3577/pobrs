// Inline handlers are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Positions of the list read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { ConfirmButton } from "../../../shared/confirm-button/ConfirmButton";
import type { JSX } from "react";
import { SetRenameForm } from "../../../tabs/sets/SetRenameForm";
import type { TreeSpecHandlers } from "../../overlay/tools/TreeSpecBar";
import { useState } from "react";

/** What the name form makes: a new spec, a copy of the selected spec, or a new name for it. */
interface Naming {
  readonly kind: "copy" | "new" | "rename";
  readonly title: string;
}

const NAMING_LABELS: Readonly<Record<Naming["kind"], string>> = {
  copy: "Copy Tree",
  new: "New Tree",
  rename: "Rename Tree",
};

interface SpecActionsProps {
  readonly specs: TreeSpecHandlers;
  /** The spec that the buttons change. */
  readonly selected: number;
  /** Selects the spec at its new position after a move. */
  readonly onSelect: (specId: number) => void;
}

async function appendSpec(
  kind: "copy" | "new",
  title: string,
  { selected, specs }: SpecActionsProps,
): Promise<boolean> {
  if (kind === "new") {
    return specs.handleCreate("tree_spec", title, false);
  }
  return specs.handleDuplicate({ activate: false, kind: "tree_spec", setId: selected, title });
}

/**
 * Saves the name form. Like upstream, a new spec or a copy joins the end of the list, and the
 * active spec stays.
 */
async function saveNaming(
  naming: Naming,
  title: string,
  props: SpecActionsProps,
): Promise<boolean> {
  const { selected, specs } = props;
  if (title.trim() === "") {
    return false;
  }
  if (naming.kind === "rename") {
    return specs.handleRename("tree_spec", selected, title);
  }
  const next = specs.sets.length + 1;
  if (await appendSpec(naming.kind, title, props)) {
    props.onSelect(next);
    return true;
  }
  return false;
}

function selectedTitle(props: SpecActionsProps): string {
  return props.specs.sets.find((spec) => spec.id === props.selected)?.title ?? "";
}

async function moveSpec(props: SpecActionsProps, step: -1 | 1): Promise<void> {
  const to = props.selected + step;
  if (await props.specs.handleMove("tree_spec", props.selected, to)) {
    props.onSelect(to);
  }
}

/** The Copy, Delete, order, New, and Rename buttons of upstream's spec list, and its name form. */
function SpecActions(props: SpecActionsProps): JSX.Element {
  const { selected, specs } = props;
  const [naming, setNaming] = useState<Naming>();
  if (naming !== undefined) {
    return (
      <div className="spec-manager-naming">
        <span>{NAMING_LABELS[naming.kind]}: Enter name for this passive tree</span>
        <SetRenameForm
          label="Tree"
          initialTitle={naming.title}
          onSubmit={async (title) => saveNaming(naming, title, props)}
          onCancel={() => {
            setNaming(undefined);
          }}
        />
      </div>
    );
  }
  return (
    <div className="spec-manager-actions">
      <button
        type="button"
        onClick={() => {
          setNaming({ kind: "copy", title: selectedTitle(props) });
        }}
      >
        Copy
      </button>
      <ConfirmButton
        key={selected}
        label="Delete"
        confirmLabel="Confirm Delete?"
        confirmAriaLabel="Confirm delete tree"
        needsConfirm
        disabled={specs.sets.length <= 1}
        onConfirm={() => {
          void specs.handleDelete("tree_spec", selected);
        }}
      />
      <button
        type="button"
        disabled={selected <= 1}
        onClick={() => {
          void moveSpec(props, -1);
        }}
      >
        Move up
      </button>
      <button
        type="button"
        disabled={selected >= specs.sets.length}
        onClick={() => {
          void moveSpec(props, 1);
        }}
      >
        Move down
      </button>
      <button
        type="button"
        onClick={() => {
          setNaming({ kind: "new", title: "New Tree" });
        }}
      >
        New
      </button>
      <button
        type="button"
        onClick={() => {
          setNaming({ kind: "rename", title: selectedTitle(props) });
        }}
      >
        Rename
      </button>
    </div>
  );
}

export { SpecActions };
