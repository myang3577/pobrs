// Inline handlers are idiomatic React.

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
  readonly game: Game;
  readonly jewelSockets: readonly TreeJewelSocketView[];
  readonly loaded: boolean;
  readonly open: boolean;
  readonly onClose: () => void;
}

/** Modal host for the `PoE` 1 Cluster Jewel Crafter, rendered outside sibling forms. */
function ClusterJewelLauncher({
  clusterCrafter,
  game,
  jewelSockets,
  loaded,
  open,
  onClose,
}: ClusterJewelLauncherProps): JSX.Element | undefined {
  if (!open || game !== "poe1" || !loaded || clusterCrafter === undefined) {
    return undefined;
  }
  return (
    <ClusterJewelModal
      clusterJewelCatalog={clusterCrafter.clusterJewelCatalog}
      clusterJewelAffixes={clusterCrafter.clusterJewelAffixes}
      jewelSockets={jewelSockets}
      onCraft={clusterCrafter.handleCraftClusterJewel}
      onClose={onClose}
    />
  );
}

export { ClusterJewelLauncher };
export type { ClusterCrafterHandlers };
