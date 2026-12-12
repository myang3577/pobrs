// The handlers open and close the modal for the current build.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { ApplyTimelessSeedRequest, Game, IpcClient } from "../../../backend/types";
import type { JSX } from "react";
import { TimelessFinderModal } from "./TimelessFinderModal";
import { useState } from "react";

interface TimelessFinderActions extends Pick<
  IpcClient,
  "findTimelessSeeds" | "timelessFallbackWeights" | "timelessFinderCatalog"
> {
  readonly onApply: (request: ApplyTimelessSeedRequest) => Promise<string | undefined>;
}

interface TimelessFinderButtonProps {
  readonly game: Game;
  readonly buildScope: string;
  readonly actions: TimelessFinderActions;
}

function TimelessFinderButton({
  actions,
  buildScope,
  game,
}: TimelessFinderButtonProps): JSX.Element | undefined {
  const [openedFor, setOpenedFor] = useState<string>();
  if (game !== "poe1") {
    return undefined;
  }
  return (
    <>
      <button
        type="button"
        onClick={() => {
          setOpenedFor(buildScope);
        }}
      >
        Find Timeless Jewel
      </button>
      {openedFor === buildScope && (
        <TimelessFinderModal
          actions={actions}
          onClose={() => {
            setOpenedFor(undefined);
          }}
        />
      )}
    </>
  );
}

export { TimelessFinderButton };
export type { TimelessFinderActions };
