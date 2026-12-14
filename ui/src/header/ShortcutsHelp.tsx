// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { isModalOpen, isTextEditing } from "../state/use-history-shortcuts";
import { useEffect, useState } from "react";
import type { JSX } from "react";
import { Modal } from "./modals/Modal";

/** The keys of the app, in the order of the upstream help file. */
const SHORTCUTS: readonly { readonly combo: string; readonly action: string }[] = [
  {
    action: "Open the Tree, Skills, Items, Calcs, Configuration, Notes, or Party tab",
    combo: "Ctrl/Cmd+1 to 7",
  },
  { action: "Open the Import/Export tab with the focus in the import box", combo: "Ctrl/Cmd+I" },
  { action: "New build (in Saved builds)", combo: "Ctrl/Cmd+N" },
  { action: "Save the build, or name it in Saved builds", combo: "Ctrl/Cmd+S" },
  { action: "Close the build (asks to save changes) and open Saved builds", combo: "Ctrl+W" },
  { action: "Undo", combo: "Ctrl/Cmd+Z" },
  { action: "Redo", combo: "Ctrl/Cmd+Shift+Z or Ctrl+Y" },
  { action: "Copy, cut, or paste the selected build (in Saved builds)", combo: "Ctrl/Cmd+C, X, V" },
  { action: "Rename the selected build (in Saved builds)", combo: "F2" },
  { action: "Load or open the selected build (in Saved builds)", combo: "Enter" },
  { action: "Delete the selected build (in Saved builds)", combo: "Delete" },
  { action: "Zoom the notes in, out, or back", combo: "Ctrl/Cmd and +, -, 0, or mouse wheel" },
  { action: "Close a dialog", combo: "Escape" },
  { action: "Show or hide this list", combo: "F1 or ?" },
  { action: "Pan the passive tree", combo: "Drag" },
  { action: "Zoom the passive tree", combo: "Mouse wheel" },
  { action: "Allocate a path, or unallocate a node", combo: "Click a node" },
  {
    action: "Choose Intelligence, Strength, or Dexterity for attribute nodes (PoE 2)",
    combo: "Hold 1/I, 2/S, or 3/D and click a node",
  },
  { action: "Change the attribute, tattoo, or jewel of a node", combo: "Right-click a node" },
  { action: "Search nodes by name or stat", combo: "Search nodes box" },
];

/** Whether the event is F1, which upstream uses for its help in each place. */
function isF1(event: KeyboardEvent): boolean {
  return event.key === "F1" && !event.ctrlKey && !event.metaKey && !event.altKey;
}

/** Whether the event is F1, or a bare `?` key that no text field or dialog uses. */
function isHelpKey(event: KeyboardEvent, open: boolean): boolean {
  if (isF1(event)) {
    return open || !isModalOpen();
  }
  if (event.key !== "?" || event.ctrlKey || event.metaKey || event.altKey) {
    return false;
  }
  return !isTextEditing(event.target) && (open || !isModalOpen());
}

/** The `?` button and key that toggle the keyboard shortcuts cheatsheet. */
function ShortcutsHelp(): JSX.Element {
  const [open, setOpen] = useState(false);
  useEffect(() => {
    function onKeyDown(event: KeyboardEvent): void {
      if (isHelpKey(event, open)) {
        event.preventDefault();
        setOpen(!open);
      }
    }
    document.addEventListener("keydown", onKeyDown);
    return (): void => {
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [open]);
  return (
    <>
      <button
        type="button"
        aria-label="Keyboard shortcuts"
        title="Keyboard shortcuts (F1 or ?)"
        onClick={() => {
          setOpen(!open);
        }}
      >
        ?
      </button>
      {open && (
        <Modal
          title="Keyboard shortcuts"
          onClose={() => {
            setOpen(false);
          }}
        >
          <dl className="shortcuts-list">
            {SHORTCUTS.map(({ action, combo }) => (
              <div key={action}>
                <dt>{combo}</dt>
                <dd>{action}</dd>
              </div>
            ))}
          </dl>
        </Modal>
      )}
    </>
  );
}

export { ShortcutsHelp };
