// Weapon sets are numbered 0, 1, and 2, as in the build file.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { AllocMode, BuildView, TreeGraphView } from "../types";
import { unallocateNodeWithSets } from "../mock-prune";

interface PassiveEditContext {
  readonly tree?: TreeGraphView | undefined;
  readonly weaponSet?: AllocMode | undefined;
}

function validateWeaponSet(game: BuildView["game"], weaponSet: AllocMode): void {
  if (weaponSet > 0 && game !== "poe2") {
    throw new Error("weapon set passive allocation is only supported for PoE 2");
  }
}

function staysMain(tree: TreeGraphView | undefined, nodeId: number): boolean {
  const node = tree?.nodes.find((entry) => entry.id === nodeId);
  return (
    node !== undefined &&
    (node.ascendancy || node.kind === "keystone" || node.kind === "socket" || node.kind === "start")
  );
}

interface WeaponSetAssignInput {
  readonly added: readonly number[];
  readonly allIds: readonly number[];
  readonly weaponSet: AllocMode;
  readonly tree?: TreeGraphView | undefined;
}

function applyWeaponSetOnAdd(
  build: BuildView,
  input: WeaponSetAssignInput,
): Pick<BuildView, "weapon_set1_nodes" | "weapon_set2_nodes"> {
  if (input.weaponSet === 0) {
    const promoted = new Set(input.allIds);
    return {
      weapon_set1_nodes: build.weapon_set1_nodes.filter((id) => !promoted.has(id)),
      weapon_set2_nodes: build.weapon_set2_nodes.filter((id) => !promoted.has(id)),
    };
  }
  const eligible = input.added.filter((id) => !staysMain(input.tree, id));
  const eligibleSet = new Set(eligible);
  const set1 = build.weapon_set1_nodes.filter((id) => !eligibleSet.has(id));
  const set2 = build.weapon_set2_nodes.filter((id) => !eligibleSet.has(id));
  if (input.weaponSet === 1) {
    return { weapon_set1_nodes: [...set1, ...eligible], weapon_set2_nodes: set2 };
  }
  return { weapon_set1_nodes: set1, weapon_set2_nodes: [...set2, ...eligible] };
}

/** Toggles one passive node in the mock build, applying weapon-set rules and pruning. */
function toggleNode(
  build: BuildView,
  nodeId: number,
  context: { readonly tree: TreeGraphView; readonly weaponSet?: AllocMode | undefined },
): BuildView {
  const weaponSet = context.weaponSet ?? 0;
  validateWeaponSet(build.game, weaponSet);
  if (build.allocated_nodes.includes(nodeId)) {
    const allocated_nodes = unallocateNodeWithSets(build.allocated_nodes, nodeId, {
      sets: { set1: build.weapon_set1_nodes, set2: build.weapon_set2_nodes },
      tree: context.tree,
    });
    const allocatedSet = new Set(allocated_nodes);
    const mastery_effects = Object.fromEntries(
      Object.entries(build.mastery_effects).filter(([key]) => allocatedSet.has(Number(key))),
    );
    return {
      ...build,
      allocated_nodes,
      mastery_effects,
      weapon_set1_nodes: build.weapon_set1_nodes.filter((id) => allocatedSet.has(id)),
      weapon_set2_nodes: build.weapon_set2_nodes.filter((id) => allocatedSet.has(id)),
    };
  }
  const allocated_nodes = [...build.allocated_nodes, nodeId];
  const sets = applyWeaponSetOnAdd(build, {
    added: [nodeId],
    allIds: [nodeId],
    tree: context.tree,
    weaponSet,
  });
  return { ...build, allocated_nodes, ...sets };
}

/** Allocates a list of passive nodes in the mock build under `weaponSet`. */
function allocateNodes(
  build: BuildView,
  nodeIds: readonly number[],
  context: PassiveEditContext = {},
): BuildView {
  const weaponSet = context.weaponSet ?? 0;
  validateWeaponSet(build.game, weaponSet);
  const added = nodeIds.filter(
    (id, index) => !build.allocated_nodes.includes(id) && nodeIds.indexOf(id) === index,
  );
  const sets = applyWeaponSetOnAdd(build, {
    added,
    allIds: nodeIds,
    tree: context.tree,
    weaponSet,
  });
  return { ...build, allocated_nodes: [...build.allocated_nodes, ...added], ...sets };
}

export { allocateNodes, toggleNode };
