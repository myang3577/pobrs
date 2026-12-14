// Inline handlers are idiomatic React; memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { JSX } from "react";
import { useState } from "react";

interface SidebarWarningsProps {
  readonly warnings: readonly string[];
}

const NONE = 0;

/**
 * The warnings of the build under the stat list, as upstream's `warnings` control: one
 * "N Warnings" line whose hover shows the warnings. It does not show without warnings.
 */
function SidebarWarnings({ warnings }: SidebarWarningsProps): JSX.Element | undefined {
  const [open, setOpen] = useState(false);
  if (warnings.length === NONE) {
    return undefined;
  }
  function show(): void {
    setOpen(true);
  }
  function hide(): void {
    setOpen(false);
  }
  return (
    <div className="sidebar-warnings">
      <button
        type="button"
        className="sidebar-warnings-count"
        aria-expanded={open}
        onMouseEnter={show}
        onMouseLeave={hide}
        onFocus={show}
        onBlur={hide}
      >
        {warnings.length} Warnings
      </button>
      {open && (
        <ul role="tooltip" aria-label="Build warnings" className="sidebar-warnings-list">
          {warnings.map((warning) => (
            <li key={warning}>{warning}</li>
          ))}
        </ul>
      )}
    </div>
  );
}

export { SidebarWarnings };
