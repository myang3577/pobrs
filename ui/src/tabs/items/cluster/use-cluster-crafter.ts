// Rust IPC payloads use null for unset socket targets.
/* oxlint-disable unicorn/no-null */

import type {
  ClusterCrafterActions,
  ClusterFormValues,
  DerivedClusterSelection,
} from "./cluster-state";
import type {
  ClusterJewelAffixPool,
  ClusterJewelCatalog,
  ClusterJewelCraftSpec,
  ClusterJewelDef,
  ClusterJewelNotableOption,
  ClusterJewelSkillDef,
  TreeJewelSocketView,
} from "../../../backend/types";
import {
  INITIAL_CLUSTER_VALUES,
  buildCrafterActions,
  createCraftSpec,
  valuesForJewel,
} from "./cluster-state";
import {
  buildClusterPreviewText,
  countAffixSlots,
  resolveSelectedExtras,
  resolveSelectedNotables,
} from "./cluster-helpers";
import { useClusterAffixPool, useClusterCatalog } from "./use-cluster-loaders";
import { useMemo, useState } from "react";
import type { SelectedExtraAffix } from "./cluster-helpers";
import { compatibleClusterSockets } from "../../../tree/path/cluster-sockets";

interface ClusterCrafterState extends ClusterCrafterActions {
  readonly affixPool: ClusterJewelAffixPool | undefined;
  readonly baseName: string;
  readonly catalog: ClusterJewelCatalog | undefined;
  readonly compatibleSockets: readonly TreeJewelSocketView[];
  readonly equipSocketNodeId: number | null;
  readonly error: string;
  readonly itemLevel: number;
  readonly loadingAffixes: boolean;
  readonly loadingCatalog: boolean;
  readonly name: string;
  readonly passiveCount: number;
  readonly poolReady: boolean;
  readonly prefixCount: number;
  readonly previewText: string;
  readonly selectedExtraAffixes: readonly SelectedExtraAffix[];
  readonly selectedJewel: ClusterJewelDef | undefined;
  readonly selectedNotables: readonly ClusterJewelNotableOption[];
  readonly selectedSkill: ClusterJewelSkillDef | undefined;
  readonly skillId: string;
  readonly sockets: number;
  readonly suffixCount: number;
  readonly buildSpec: () => ClusterJewelCraftSpec | undefined;
}

function useClusterDerived(
  catalog: ClusterJewelCatalog | undefined,
  affixPool: ClusterJewelAffixPool | undefined,
  values: ClusterFormValues,
): DerivedClusterSelection {
  const selectedJewel = useMemo(
    () => catalog?.jewels.find((jewel) => jewel.base_name === values.baseName),
    [catalog, values.baseName],
  );
  const selectedSkill = useMemo(
    () => selectedJewel?.skills.find((skill) => skill.id === values.skillId),
    [selectedJewel, values.skillId],
  );
  const selectedNotables = useMemo(
    () => resolveSelectedNotables(affixPool, values.notableIds),
    [affixPool, values.notableIds],
  );
  const selectedExtraAffixes = useMemo(
    () => resolveSelectedExtras(affixPool, values.extraAffixIds),
    [affixPool, values.extraAffixIds],
  );
  const counts = useMemo(
    () => countAffixSlots(selectedNotables, selectedExtraAffixes),
    [selectedExtraAffixes, selectedNotables],
  );
  const previewText = useMemo(
    () =>
      buildClusterPreviewText({
        extraAffixes: selectedExtraAffixes,
        itemLevel: values.itemLevel,
        jewel: selectedJewel,
        name: values.name,
        notables: selectedNotables,
        passiveCount: values.passiveCount,
        skill: selectedSkill,
        sockets: values.sockets,
      }),
    [selectedExtraAffixes, selectedJewel, selectedNotables, selectedSkill, values],
  );
  return {
    counts,
    previewText,
    selectedExtraAffixes,
    selectedJewel,
    selectedNotables,
    selectedSkill,
  };
}

interface UseClusterCrafterOptions {
  readonly clusterJewelAffixes: (
    baseName: string,
    skillId: string,
  ) => Promise<ClusterJewelAffixPool>;
  readonly clusterJewelCatalog: () => Promise<ClusterJewelCatalog>;
  readonly jewelSockets: readonly TreeJewelSocketView[];
}

function activeSocketNodeId(
  selectedNodeId: number | null,
  sockets: readonly TreeJewelSocketView[],
): number | null {
  if (selectedNodeId === null || !sockets.some((socket) => socket.node_id === selectedNodeId)) {
    return null;
  }
  return selectedNodeId;
}

/** Loads the `PoE` 1 cluster jewel catalog and skill affix pools while enforcing 2P/2S budgets. */
function useClusterCrafter({
  clusterJewelAffixes,
  clusterJewelCatalog,
  jewelSockets,
}: UseClusterCrafterOptions): ClusterCrafterState {
  const [values, setValues] = useState<ClusterFormValues>(INITIAL_CLUSTER_VALUES);
  const catalogState = useClusterCatalog(clusterJewelCatalog, (initial) => {
    setValues((prev) => valuesForJewel(prev, initial, jewelSockets));
  });
  const poolState = useClusterAffixPool(clusterJewelAffixes, values.baseName, values.skillId);
  const derived = useClusterDerived(catalogState.catalog, poolState.affixPool, values);
  const compatibleSockets = useMemo(
    () => compatibleClusterSockets(jewelSockets, derived.selectedJewel?.size),
    [derived.selectedJewel?.size, jewelSockets],
  );
  const equipSocketNodeId = activeSocketNodeId(values.equipSocketNodeId, compatibleSockets);
  const poolReady = !poolState.loading && poolState.affixPool !== undefined;
  const actions = buildCrafterActions({
    affixPool: poolState.affixPool,
    catalog: catalogState.catalog,
    derived,
    jewelSockets,
    setValues,
  });

  return {
    ...actions,
    affixPool: poolState.affixPool,
    baseName: values.baseName,
    buildSpec: () =>
      createCraftSpec({
        equipSocketNodeId,
        jewel: derived.selectedJewel,
        poolReady,
        selectedExtraAffixes: derived.selectedExtraAffixes,
        selectedNotables: derived.selectedNotables,
        skill: derived.selectedSkill,
        values,
      }),
    catalog: catalogState.catalog,
    compatibleSockets,
    equipSocketNodeId,
    error: catalogState.error || poolState.error,
    itemLevel: values.itemLevel,
    loadingAffixes: poolState.loading,
    loadingCatalog: catalogState.loading,
    name: values.name,
    passiveCount: values.passiveCount,
    poolReady,
    prefixCount: derived.counts.prefixes,
    previewText: derived.previewText,
    selectedExtraAffixes: derived.selectedExtraAffixes,
    selectedJewel: derived.selectedJewel,
    selectedNotables: derived.selectedNotables,
    selectedSkill: derived.selectedSkill,
    skillId: values.skillId,
    sockets: values.sockets,
    suffixCount: derived.counts.suffixes,
  };
}

export { useClusterCrafter };
export type { ClusterCrafterState };
