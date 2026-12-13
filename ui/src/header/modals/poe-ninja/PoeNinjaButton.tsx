// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { BuildView, TreeGraphView } from "../../../backend/types";
import type { JSX } from "react";
import { SimilarBuildsModal } from "./SimilarBuildsModal";
import { useState } from "react";

interface PoeNinjaButtonProps {
  readonly build: BuildView | undefined;
  readonly tree: TreeGraphView | undefined;
  /** Opens a poe.ninja page in the browser of the system. */
  readonly onOpenUrl: (url: string) => Promise<void>;
}

/** Opens the search for similar builds on poe.ninja. Disabled without a build. */
function PoeNinjaButton({ build, tree, onOpenUrl }: PoeNinjaButtonProps): JSX.Element {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button
        type="button"
        title="Find similar builds on poe.ninja"
        disabled={build === undefined}
        onClick={() => {
          setOpen(true);
        }}
      >
        poe.ninja
      </button>
      {open && build !== undefined && (
        <SimilarBuildsModal
          build={build}
          tree={tree}
          onOpenUrl={onOpenUrl}
          onClose={() => {
            setOpen(false);
          }}
        />
      )}
    </>
  );
}

export { PoeNinjaButton };
