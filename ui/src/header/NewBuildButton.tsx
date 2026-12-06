// Inline click wrapper avoids leaking the DOM event into a zero-arg callback.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { JSX } from "react";

interface NewBuildButtonProps {
  readonly onNewBuild: () => void;
}

/** Starts a clean build for the active game; unsaved changes are guarded by the app shell. */
function NewBuildButton({ onNewBuild }: NewBuildButtonProps): JSX.Element {
  return (
    <button
      type="button"
      onClick={() => {
        onNewBuild();
      }}
    >
      New Build
    </button>
  );
}

export { NewBuildButton };
