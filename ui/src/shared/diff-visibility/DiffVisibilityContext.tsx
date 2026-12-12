// DOM keyboard events are mutable browser types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX, ReactNode } from "react";
import { isModalOpen, isTextEditing } from "../../state/use-history-shortcuts";
import { useCallback, useEffect, useMemo, useState } from "react";
import { DiffVisibilityContext } from "./diff-visibility";
import { DiffsHiddenChip } from "./DiffsHiddenChip";

/** Ctrl or Cmd+D without other modifiers. */
function isDiffToggleKey(event: KeyboardEvent): boolean {
  return (
    (event.ctrlKey || event.metaKey) &&
    !event.altKey &&
    !event.shiftKey &&
    event.key.toLowerCase() === "d"
  );
}

interface DiffVisibilityProviderProps {
  readonly children: ReactNode;
  /** Whether the build shows the diffs, as it was saved. */
  readonly shown: boolean;
  /** Keeps a toggle in the build, so that a save writes it. */
  readonly onChange: (shown: boolean) => void;
}

/** The shown state of the build, until a toggle changes it. A new `shown` replaces the toggle. */
interface Toggled {
  readonly from: boolean;
  readonly value: boolean;
}

/**
 * Holds the diff visibility, toggles it on Ctrl or Cmd+D, and shows a status chip while diffs are
 * hidden. The shortcut does nothing while a text field has the focus or a dialog is open.
 */
function DiffVisibilityProvider({
  children,
  shown,
  onChange,
}: DiffVisibilityProviderProps): JSX.Element {
  const [toggled, setToggled] = useState<Toggled>({ from: shown, value: shown });
  let showDiffs = shown;
  if (toggled.from === shown) {
    showDiffs = toggled.value;
  }
  const toggleShowDiffs = useCallback(() => {
    const next = !showDiffs;
    setToggled({ from: shown, value: next });
    onChange(next);
  }, [onChange, showDiffs, shown]);
  useEffect(() => {
    function onKeyDown(event: KeyboardEvent): void {
      if (!isDiffToggleKey(event) || isTextEditing(event.target) || isModalOpen()) {
        return;
      }
      event.preventDefault();
      if (!event.repeat) {
        toggleShowDiffs();
      }
    }
    document.addEventListener("keydown", onKeyDown);
    return (): void => {
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [toggleShowDiffs]);
  const value = useMemo(() => ({ showDiffs, toggleShowDiffs }), [showDiffs, toggleShowDiffs]);
  return (
    <DiffVisibilityContext value={value}>
      <DiffsHiddenChip />
      {children}
    </DiffVisibilityContext>
  );
}

export { DiffVisibilityProvider };
