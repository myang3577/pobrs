// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { IMPORT_MODES, MODE_LABELS } from "./import-mode";
import type { ImportMode } from "./import-mode";
import type { JSX } from "react";

interface ImportModeSelectProps {
  readonly mode: ImportMode;
  /** Whether the build has a saved file, which "Import to this build" replaces. */
  readonly hasSavedFile: boolean;
  readonly onChange: (mode: ImportMode) => void;
}

/** The import mode list of the import box. */
function ImportModeSelect({ mode, hasSavedFile, onChange }: ImportModeSelectProps): JSX.Element {
  return (
    <select
      aria-label="Import mode"
      value={mode}
      onChange={(event) => {
        const next = IMPORT_MODES.find((candidate) => candidate === event.target.value);
        if (next !== undefined) {
          onChange(next);
        }
      }}
    >
      {IMPORT_MODES.map((candidate) => (
        <option
          key={candidate}
          value={candidate}
          disabled={candidate === "active" && !hasSavedFile}
        >
          {MODE_LABELS[candidate]}
        </option>
      ))}
    </select>
  );
}

export { ImportModeSelect };
