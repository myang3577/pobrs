// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { isModalOpen, isTextEditing } from "../state/use-history-shortcuts";
import { useEffect, useState } from "react";
import type { JSX } from "react";
import { Modal } from "./modals/Modal";

const APP_NAME = "pobrs";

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
  { action: "Show or hide About and help", combo: "F1 or ?" },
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

interface AboutFooterProps {
  /** Application version from backend status, when loaded. */
  readonly appVersion: string | undefined;
}

/** Whether the event is F1, which upstream uses for its About/help popup. */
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

function versionLabelOf(appVersion: string | undefined): string {
  if (appVersion === undefined) {
    return "";
  }
  return `Version: ${appVersion}`;
}

function headingOf(appVersion: string | undefined): string {
  if (appVersion === undefined) {
    return APP_NAME;
  }
  return `${APP_NAME} v${appVersion}`;
}

/**
 * Bottom footer of the left sidebar, matching upstream `Main.lua`: `About` button (with `F1`
 * shortcut) alongside the application name and version labels.
 */
function AboutFooter({ appVersion }: AboutFooterProps): JSX.Element {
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

  const versionText = versionLabelOf(appVersion);
  return (
    <footer className="sidebar-footer">
      <button
        type="button"
        title="About and keyboard shortcuts (F1)"
        onClick={() => {
          setOpen(!open);
        }}
      >
        About
      </button>
      <div className="sidebar-footer-meta">
        <span>{APP_NAME}</span>
        {versionText !== "" && <span className="muted">{versionText}</span>}
      </div>
      {open && (
        <Modal
          title="About"
          onClose={() => {
            setOpen(false);
          }}
        >
          <div className="about-meta">
            <strong>{headingOf(appVersion)}</strong>
            <span className="muted">Based on Path of Building Community Fork</span>
          </div>
          <h3>Help</h3>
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
    </footer>
  );
}

export { AboutFooter };
