// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { BuildDiff, BuildView } from "../../backend/types";
import { BuildCompareModal } from "../modals/compare/BuildCompareModal";
import type { JSX } from "react";
import { useState } from "react";

interface ViewDiffButtonProps {
  readonly name: string;
  readonly build: BuildView;
  readonly compare: (name: string) => Promise<BuildDiff>;
}

/** Opens the structural diff of the active build and the saved baseline build. */
function ViewDiffButton({ name, build, compare }: ViewDiffButtonProps): JSX.Element {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button
        type="button"
        title="Show the tree, item, skill, and config differences to the saved build"
        onClick={() => {
          setOpen(true);
        }}
      >
        View diff
      </button>
      {open && (
        <BuildCompareModal
          name={name}
          build={build}
          compare={compare}
          onClose={() => {
            setOpen(false);
          }}
        />
      )}
    </>
  );
}

export { ViewDiffButton };
