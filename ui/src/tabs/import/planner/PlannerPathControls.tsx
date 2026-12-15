// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildPlanner } from "./use-build-planner";
import type { JSX } from "react";

/** The longest path that upstream accepts. */
const MAX_PATH_LENGTH = 260;

/** The save location, or the editable full path, and the folder button. */
function PlannerPathControls({ planner }: { readonly planner: BuildPlanner }): JSX.Element {
  const { path, showFullPath, setShowFullPath } = planner;
  return (
    <>
      {showFullPath && (
        <label>
          Path
          <input
            type="text"
            maxLength={MAX_PATH_LENGTH}
            value={path.path}
            onChange={(event) => {
              path.setPath(event.target.value);
            }}
          />
        </label>
      )}
      {!showFullPath && <p className="muted">Save location: {path.displayPath}</p>}
      <div className="import-actions">
        <button
          type="button"
          title="Open the BuildPlanner export folder."
          onClick={() => {
            void planner.openFolder();
          }}
        >
          Open Folder
        </button>
        <label className="check" title="Reveal the editable absolute save path.">
          Show full path
          <input
            type="checkbox"
            checked={showFullPath}
            onChange={(event) => {
              setShowFullPath(event.target.checked);
            }}
          />
        </label>
      </div>
    </>
  );
}

export { PlannerPathControls };
