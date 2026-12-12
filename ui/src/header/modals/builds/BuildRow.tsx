// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-array-as-prop, react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { HTMLAttributes, JSX } from "react";
import { characterText, folderOf, nameOf } from "./list-rules";
import { EntryForm } from "./EntryForm";
import type { ListMoves } from "./moves/use-list-moves";
import type { ListRow } from "./list-rules";
import { SavedBuildDeleteButtons } from "./SavedBuildDeleteButtons";

/** What the user does with a row. */
type RowAction = "copy" | "delete" | "rename";

/** The actions on a row of the list. */
interface RowHandlers {
  /** Opens a folder or loads a build. */
  readonly onOpen: (row: ListRow) => void;
  /** Starts an action. */
  readonly onAction: (row: ListRow, action: RowAction) => void;
  /** Ends the action without a change. */
  readonly onCancel: () => void;
  readonly onRename: (row: ListRow, path: string) => void;
  readonly onCopy: (row: ListRow, path: string) => void;
  readonly onDelete: (row: ListRow) => void;
}

interface BuildRowProps {
  readonly row: ListRow;
  /** Path of the row from the open folder. */
  readonly shownPath: string;
  readonly active: boolean;
  readonly busy: boolean;
  /** The action on this row that waits for the user. */
  readonly action: RowAction | undefined;
  readonly folders: readonly string[];
  readonly handlers: RowHandlers;
  readonly moves: Pick<ListMoves, "isCut" | "rowProps">;
}

const ACTION_LABELS: Readonly<Record<"copy" | "rename", string>> = {
  copy: "Copy",
  rename: "Rename",
};

const OPEN_LABELS: Readonly<Record<ListRow["kind"], string>> = { build: "Load", folder: "Open" };

/** The name of a row in the accessible names of its buttons. */
function rowName({ kind, path }: ListRow): string {
  if (kind === "folder") {
    return `folder ${path}`;
  }
  return path;
}

function dateText(modified: number | null): string {
  if (modified === null) {
    return "";
  }
  return new Date(modified).toLocaleDateString("en-US");
}

/** The name form of a rename or a copy. */
function renderForm({
  row,
  action,
  busy,
  folders,
  handlers,
}: BuildRowProps): JSX.Element | undefined {
  if (action !== "copy" && action !== "rename") {
    return undefined;
  }
  const label = ACTION_LABELS[action];
  return (
    <EntryForm
      key={action}
      label={label}
      title={`${label} ${rowName(row)}`}
      initialName={nameOf(row.path)}
      initialFolder={folderOf(row.path)}
      folders={folders.filter(
        (path) => row.kind === "build" || !`${path}/`.startsWith(`${row.path}/`),
      )}
      busy={busy}
      onSubmit={(path) => {
        if (action === "copy") {
          handlers.onCopy(row, path);
        } else {
          handlers.onRename(row, path);
        }
      }}
      onCancel={() => {
        handlers.onCancel();
      }}
    />
  );
}

/** The name, the character, and the date of a row. */
function renderLabel({ row, shownPath, active }: BuildRowProps): JSX.Element {
  return (
    <>
      <span>{shownPath}</span>
      {active && <small className="muted">(active)</small>}
      {row.build !== undefined && <small className="muted">{characterText(row.build)}</small>}
      <small className="muted">{dateText(row.modified)}</small>
    </>
  );
}

/** The keys and the drag and drop of a row. A row with an open form has none, so that a drag in
 * its text box selects text. */
function rowProps({ row, action, moves }: BuildRowProps): HTMLAttributes<HTMLLIElement> {
  if (action === undefined) {
    return moves.rowProps(row);
  }
  return {};
}

/** One saved build or folder, with its actions. */
function BuildRow(props: BuildRowProps): JSX.Element {
  const { row, busy, action, handlers, moves } = props;
  const name = rowName(row);
  const open = OPEN_LABELS[row.kind];
  return (
    <li data-kind={row.kind} data-cut={moves.isCut(row)} aria-label={name} {...rowProps(props)}>
      <div className="builds-row">
        {renderLabel(props)}
        <button
          type="button"
          aria-label={`${open} ${name}`}
          disabled={busy}
          onClick={() => {
            handlers.onOpen(row);
          }}
        >
          {open}
        </button>
        {(["rename", "copy"] as const).map((kind) => (
          <button
            key={kind}
            type="button"
            aria-label={`${ACTION_LABELS[kind]} ${name}`}
            aria-expanded={action === kind}
            disabled={busy}
            onClick={() => {
              handlers.onAction(row, kind);
            }}
          >
            {ACTION_LABELS[kind]}
          </button>
        ))}
        <SavedBuildDeleteButtons
          name={name}
          busy={busy}
          confirming={action === "delete"}
          onRequest={() => {
            handlers.onAction(row, "delete");
          }}
          onCancel={() => {
            handlers.onCancel();
          }}
          onConfirm={() => {
            handlers.onDelete(row);
          }}
        />
      </div>
      {action === "delete" && row.kind === "folder" && (
        <p className="banner warn">
          Delete the folder &ldquo;{row.path}&rdquo; and all builds in it? You cannot undo this.
        </p>
      )}
      {renderForm(props)}
    </li>
  );
}

export { BuildRow };
export type { RowAction, RowHandlers };
