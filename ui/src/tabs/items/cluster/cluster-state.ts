// Cluster jewel defaults and 1..100 item level bounds read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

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
  DEFAULT_CLUSTER_ITEM_LEVEL,
  clampInt,
  findTierInPool,
  hasSlotRoom,
} from "./cluster-helpers";
import type { SelectedExtraAffix } from "./cluster-helpers";
import { isCompatibleClusterSocket } from "../../../tree/path/cluster-sockets";

interface ClusterFormValues {
  readonly baseName: string;
  readonly equipSocketNodeId: number | null;
  readonly extraAffixIds: readonly string[];
  readonly itemLevel: number;
  readonly name: string;
  readonly notableIds: readonly string[];
  readonly passiveCount: number;
  readonly skillId: string;
  readonly sockets: number;
}

const INITIAL_CLUSTER_VALUES: ClusterFormValues = {
  baseName: "",
  equipSocketNodeId: null,
  extraAffixIds: [],
  itemLevel: DEFAULT_CLUSTER_ITEM_LEVEL,
  name: "",
  notableIds: [],
  passiveCount: 8,
  skillId: "",
  sockets: 2,
};

function validSocketForJewel(
  prevNodeId: number | null,
  jewel: ClusterJewelDef,
  jewelSockets: readonly TreeJewelSocketView[],
): number | null {
  if (prevNodeId === null) {
    return null;
  }
  const socket = jewelSockets.find((entry) => entry.node_id === prevNodeId);
  if (socket === undefined || !isCompatibleClusterSocket(socket, jewel.size)) {
    return null;
  }
  return prevNodeId;
}

function valuesForJewel(
  prev: ClusterFormValues,
  jewel: ClusterJewelDef,
  jewelSockets: readonly TreeJewelSocketView[] = [],
): ClusterFormValues {
  return {
    ...prev,
    baseName: jewel.base_name,
    equipSocketNodeId: validSocketForJewel(prev.equipSocketNodeId, jewel, jewelSockets),
    extraAffixIds: [],
    notableIds: [],
    passiveCount: jewel.min_nodes,
    skillId: jewel.skills[0]?.id ?? "",
    sockets: jewel.max_sockets,
  };
}

function optionalTrimmed(text: string): string | null {
  const trimmed = text.trim();
  if (trimmed === "") {
    return null;
  }
  return trimmed;
}

function createCraftSpec(input: {
  readonly equipSocketNodeId: number | null;
  readonly jewel: ClusterJewelDef | undefined;
  readonly poolReady: boolean;
  readonly selectedExtraAffixes: readonly SelectedExtraAffix[];
  readonly selectedNotables: readonly ClusterJewelNotableOption[];
  readonly skill: ClusterJewelSkillDef | undefined;
  readonly values: ClusterFormValues;
}): ClusterJewelCraftSpec | undefined {
  const {
    equipSocketNodeId,
    jewel,
    poolReady,
    selectedExtraAffixes,
    selectedNotables,
    skill,
    values,
  } = input;
  if (!poolReady || jewel === undefined || skill === undefined) {
    return undefined;
  }
  return {
    base_name: jewel.base_name,
    equip_socket_node_id: equipSocketNodeId,
    extra_affix_ids: selectedExtraAffixes.map((entry) => entry.affixId),
    item_level: values.itemLevel,
    name: optionalTrimmed(values.name),
    notables: selectedNotables.map((entry) => entry.id),
    passive_count: clampInt(values.passiveCount, jewel.min_nodes, jewel.max_nodes),
    skill_id: skill.id,
    sockets: clampInt(values.sockets, 0, jewel.max_sockets),
  };
}

function toggleNotableIds(input: {
  readonly counts: { readonly prefixes: number; readonly suffixes: number };
  readonly maxNotables: number;
  readonly notableId: string;
  readonly pool: ClusterJewelAffixPool | undefined;
  readonly prev: readonly string[];
}): readonly string[] {
  if (input.prev.includes(input.notableId)) {
    return input.prev.filter((id) => id !== input.notableId);
  }
  const candidate = input.pool?.notables.find((entry) => entry.id === input.notableId);
  if (
    candidate === undefined ||
    input.prev.length >= input.maxNotables ||
    !hasSlotRoom(candidate.affix_type, input.counts)
  ) {
    return input.prev;
  }
  return [...input.prev, input.notableId];
}

function appendExtraAffixId(input: {
  readonly counts: { readonly prefixes: number; readonly suffixes: number };
  readonly pool: ClusterJewelAffixPool | undefined;
  readonly prev: readonly string[];
  readonly selectedExtras: readonly SelectedExtraAffix[];
  readonly tierId: string;
}): readonly string[] {
  const found = findTierInPool(input.pool, input.tierId);
  if (
    found === undefined ||
    input.selectedExtras.some((entry) => entry.group === found.group.group) ||
    !hasSlotRoom(found.group.affix_type, input.counts)
  ) {
    return input.prev;
  }
  return [...input.prev, found.tier.id];
}

interface DerivedClusterSelection {
  readonly counts: { readonly prefixes: number; readonly suffixes: number };
  readonly previewText: string;
  readonly selectedExtraAffixes: readonly SelectedExtraAffix[];
  readonly selectedJewel: ClusterJewelDef | undefined;
  readonly selectedNotables: readonly ClusterJewelNotableOption[];
  readonly selectedSkill: ClusterJewelSkillDef | undefined;
}

interface ClusterCrafterActions {
  readonly handleAddExtraAffix: (tierId: string) => void;
  readonly handleRemoveExtraAffix: (affixId: string) => void;
  readonly handleRemoveNotable: (notableId: string) => void;
  readonly handleToggleNotable: (notableId: string) => void;
  readonly selectBase: (nextBaseName: string) => void;
  readonly selectSkill: (nextSkillId: string) => void;
  readonly setEquipSocketNodeId: (nodeId: number | null) => void;
  readonly setItemLevel: (level: number) => void;
  readonly setName: (name: string) => void;
  readonly setPassiveCount: (count: number) => void;
  readonly setSockets: (count: number) => void;
}

function buildCrafterActions(input: {
  readonly affixPool: ClusterJewelAffixPool | undefined;
  readonly catalog: ClusterJewelCatalog | undefined;
  readonly derived: DerivedClusterSelection;
  readonly jewelSockets: readonly TreeJewelSocketView[];
  readonly setValues: (updater: (prev: ClusterFormValues) => ClusterFormValues) => void;
}): ClusterCrafterActions {
  const { affixPool, catalog, derived, jewelSockets, setValues } = input;
  return {
    handleAddExtraAffix: (tierId) => {
      setValues((prev) => ({
        ...prev,
        extraAffixIds: appendExtraAffixId({
          counts: derived.counts,
          pool: affixPool,
          prev: prev.extraAffixIds,
          selectedExtras: derived.selectedExtraAffixes,
          tierId,
        }),
      }));
    },
    handleRemoveExtraAffix: (affixId) => {
      setValues((prev) => ({
        ...prev,
        extraAffixIds: prev.extraAffixIds.filter((id) => id !== affixId),
      }));
    },
    handleRemoveNotable: (notableId) => {
      setValues((prev) => ({
        ...prev,
        notableIds: prev.notableIds.filter((id) => id !== notableId),
      }));
    },
    handleToggleNotable: (notableId) => {
      setValues((prev) => ({
        ...prev,
        notableIds: toggleNotableIds({
          counts: derived.counts,
          maxNotables: derived.selectedJewel?.max_notables ?? 0,
          notableId,
          pool: affixPool,
          prev: prev.notableIds,
        }),
      }));
    },
    selectBase: (nextBaseName) => {
      const next = catalog?.jewels.find((jewel) => jewel.base_name === nextBaseName);
      if (next !== undefined) {
        setValues((prev) => valuesForJewel(prev, next, jewelSockets));
      }
    },
    selectSkill: (skillId) => {
      setValues((prev) => ({ ...prev, extraAffixIds: [], notableIds: [], skillId }));
    },
    setEquipSocketNodeId: (equipSocketNodeId) => {
      setValues((prev) => ({ ...prev, equipSocketNodeId }));
    },
    setItemLevel: (level) => {
      setValues((prev) => ({ ...prev, itemLevel: clampInt(level, 1, 100) }));
    },
    setName: (name) => {
      setValues((prev) => ({ ...prev, name }));
    },
    setPassiveCount: (count) => {
      if (derived.selectedJewel !== undefined) {
        const clamped = clampInt(
          count,
          derived.selectedJewel.min_nodes,
          derived.selectedJewel.max_nodes,
        );
        setValues((prev) => ({ ...prev, passiveCount: clamped }));
      }
    },
    setSockets: (count) => {
      if (derived.selectedJewel !== undefined) {
        const clamped = clampInt(count, 0, derived.selectedJewel.max_sockets);
        setValues((prev) => ({ ...prev, sockets: clamped }));
      }
    },
  };
}

export { INITIAL_CLUSTER_VALUES, buildCrafterActions, createCraftSpec, valuesForJewel };
export type { ClusterCrafterActions, ClusterFormValues, DerivedClusterSelection };
