// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { useEffect, useRef } from "react";
import type { Tab } from "../../workspace/Workspace";
import { isModalOpen } from "../use-history-shortcuts";

/** The tabs of Ctrl+1 to Ctrl+7, in the order of upstream `Build.lua`. */
const NUMBERED_TABS: Readonly<Record<string, Tab>> = {
  Digit1: "Tree",
  Digit2: "Skills",
  Digit3: "Items",
  Digit4: "Calcs",
  Digit5: "Config",
  Digit6: "Notes",
  Digit7: "Party",
};

type AppShortcut =
  | { readonly kind: "closeBuild" }
  | { readonly kind: "import" }
  | { readonly kind: "tab"; readonly tab: Tab };

/** Whether the event has Ctrl or Cmd, and no other modifier. */
function isCommand(event: KeyboardEvent): boolean {
  return (event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey;
}

/**
 * The shortcut of a letter key. Cmd+W closes the window on macOS, so only Ctrl+W closes the
 * build.
 */
function letterShortcut(event: KeyboardEvent): AppShortcut | undefined {
  const key = event.key.toLowerCase();
  if (key === "i") {
    return { kind: "import" };
  }
  if (key === "w" && event.ctrlKey) {
    return { kind: "closeBuild" };
  }
  return undefined;
}

/**
 * The shortcut of the build view of upstream `Build.lua`: Ctrl+1 to Ctrl+6 open a tab, Ctrl+I the
 * import box, and Ctrl+W closes the build. Cmd also works on macOS. A digit key counts by its
 * place, so other keyboard layouts work too.
 */
function appShortcut(event: KeyboardEvent): AppShortcut | undefined {
  if (!isCommand(event)) {
    return undefined;
  }
  const tab = NUMBERED_TABS[event.code];
  if (tab !== undefined) {
    return { kind: "tab", tab };
  }
  return letterShortcut(event);
}

/** Runs the handler of a shortcut. */
function runShortcut(shortcut: AppShortcut, handlers: AppShortcutHandlers): void {
  if (shortcut.kind === "tab") {
    handlers.onTab(shortcut.tab);
  } else if (shortcut.kind === "import") {
    handlers.onImport();
  } else {
    handlers.onCloseBuild();
  }
}

interface AppShortcutHandlers {
  readonly onTab: (tab: Tab) => void;
  /** Opens the Import/Export tab with the focus in its import box. */
  readonly onImport: () => void;
  /** Closes the build, after the question about unsaved changes, and opens the build list. */
  readonly onCloseBuild: () => void;
}

/** The keys of the build view. They do nothing while a dialog is open. */
function useAppShortcuts(handlers: AppShortcutHandlers): void {
  const handlersRef = useRef(handlers);
  useEffect(() => {
    handlersRef.current = handlers;
  });
  useEffect(() => {
    function onKeyDown(event: KeyboardEvent): void {
      const shortcut = appShortcut(event);
      if (shortcut === undefined) {
        return;
      }
      event.preventDefault();
      if (!event.repeat && !isModalOpen()) {
        runShortcut(shortcut, handlersRef.current);
      }
    }
    document.addEventListener("keydown", onKeyDown);
    return (): void => {
      document.removeEventListener("keydown", onKeyDown);
    };
  }, []);
}

export { useAppShortcuts };
