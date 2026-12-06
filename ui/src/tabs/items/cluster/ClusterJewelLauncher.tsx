// Inline handlers are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props carry readonly socket lists and async callbacks.

import type {
  ClusterJewelAffixPool,
  ClusterJewelCatalog,
  ClusterJewelCraftSpec,
  Game,
  TreeJewelSocketView,
} from "../../../backend/types";
import { ClusterJewelModal } from "./ClusterJewelModal";
import type { JSX } from "react";
import { useState } from "react";

interface ClusterCrafterHandlers {
  readonly clusterJewelAffixes: (
    baseName: string,
    skillId: string,
  ) => Promise<ClusterJewelAffixPool>;
  readonly clusterJewelCatalog: () => Promise<ClusterJewelCatalog>;
  readonly handleCraftClusterJewel: (spec: ClusterJewelCraftSpec) => Promise<string | undefined>;
}

interface ClusterJewelLauncherProps {
  readonly clusterCrafter?: ClusterCrafterHandlers | undefined;
  readonly disabled: boolean;
  readonly game: Game;
  readonly jewelSockets: readonly TreeJewelSocketView[];
  readonly loaded: boolean;
}

/** Button and modal launcher for the `PoE` 1 Cluster Jewel Crafter. */
function ClusterJewelLauncher({
  clusterCrafter,
  disabled,
  game,
  jewelSockets,
  loaded,
}: ClusterJewelLauncherProps): JSX.Element | undefined {
  const [open, setOpen] = useState(false);
  if (game !== "poe1" || !loaded || clusterCrafter === undefined) {
    return undefined;
  }
  return (
    <>
      <button
        type="button"
        disabled={disabled}
        onClick={() => {
          setOpen(true);
        }}
      >
        Craft Cluster Jewel
      </button>
      {open && (
        <ClusterJewelModal
          clusterJewelCatalog={clusterCrafter.clusterJewelCatalog}
          clusterJewelAffixes={clusterCrafter.clusterJewelAffixes}
          jewelSockets={jewelSockets}
          onCraft={clusterCrafter.handleCraftClusterJewel}
          onClose={() => {
            setOpen(false);
          }}
        />
      )}
    </>
  );
}

export { ClusterJewelLauncher };
export type { ClusterCrafterHandlers };
