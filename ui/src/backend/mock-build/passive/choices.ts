// The override fixtures mirror the Rust `Option::None` payloads.
/* oxlint-disable eslint/no-ternary, unicorn/no-null */

import type { BuildView, NodeOverrideView, PassiveAttribute, TreeGraphView } from "../../types";

const ATTRIBUTE_NAMES: Readonly<Record<PassiveAttribute, string>> = {
  cost_efficiency: "Cost Efficiency",
  damage: "Damage",
  defences: "Defences",
  dexterity: "Dexterity",
  intelligence: "Intelligence",
  strength: "Strength",
};

function attributeNodes(
  tree: TreeGraphView | undefined,
  ids: readonly number[],
): readonly number[] {
  const choices = new Set(
    (tree?.nodes ?? []).filter((node) => node.choice?.kind === "attribute").map((node) => node.id),
  );
  return ids.filter((id) => choices.has(id));
}

function attributeOverride(nodeId: number, attribute: PassiveAttribute): NodeOverrideView {
  const name = ATTRIBUTE_NAMES[attribute];
  return {
    active_effect_image: null,
    icon: `Art/2DArt/SkillIcons/passives/plus${attribute}.dds`,
    name,
    node_id: nodeId,
    stats: [`+5 to ${name}`],
  };
}

/** The overrides after the attribute nodes of `ids` give `attribute`. */
function withAttributes(
  build: BuildView,
  ids: readonly number[],
  choice: { readonly attribute: PassiveAttribute; readonly tree: TreeGraphView | undefined },
): readonly NodeOverrideView[] {
  const nodes = attributeNodes(choice.tree, ids);
  return [
    ...build.node_overrides.filter((entry) => !nodes.includes(entry.node_id)),
    ...nodes.map((id) => attributeOverride(id, choice.attribute)),
  ];
}

/** The overrides without the attributes of unallocated nodes. */
function withoutUnallocatedAttributes(
  build: BuildView,
  allocated: readonly number[],
  tree: TreeGraphView,
): readonly NodeOverrideView[] {
  const overridden = build.node_overrides.map((entry) => entry.node_id);
  const dropped = new Set(attributeNodes(tree, overridden).filter((id) => !allocated.includes(id)));
  return build.node_overrides.filter((entry) => !dropped.has(entry.node_id));
}

/** Sets the attribute of an allocated attribute node in the mock build. */
function setNodeAttribute(
  build: BuildView,
  nodeId: number,
  choice: { readonly attribute: PassiveAttribute; readonly tree: TreeGraphView },
): BuildView {
  const [attributeNode] = attributeNodes(choice.tree, [nodeId]);
  if (attributeNode === undefined) {
    throw new Error(`node ${nodeId} is not an attribute node`);
  }
  if (!build.allocated_nodes.includes(nodeId)) {
    throw new Error(`attribute node ${nodeId} is not allocated`);
  }
  return {
    ...build,
    node_overrides: withAttributes(build, [nodeId], choice),
    path_attribute: choice.attribute,
  };
}

/** Sets or clears the tattoo of a node in the mock build. */
function setNodeTattoo(
  build: BuildView,
  nodeId: number,
  choice: { readonly name: string | null; readonly tree: TreeGraphView },
): BuildView {
  const rest = build.node_overrides.filter((entry) => entry.node_id !== nodeId);
  if (choice.name === null) {
    return { ...build, node_overrides: rest };
  }
  const offered = choice.tree.nodes.find((node) => node.id === nodeId)?.choice;
  const tattoo =
    offered?.kind === "tattoo"
      ? choice.tree.tattoo_groups?.[offered.group]?.find((entry) => entry.name === choice.name)
      : undefined;
  if (tattoo === undefined) {
    throw new Error(`node ${nodeId} does not accept the tattoo '${choice.name}'`);
  }
  const { name, stats } = tattoo;
  return {
    ...build,
    node_overrides: [
      ...rest,
      { active_effect_image: null, icon: null, name, node_id: nodeId, stats },
    ],
  };
}

/** Sets or removes the author note of a node in the mock build, like `set_node_note`. */
function setNodeNote(build: BuildView, nodeId: number, text: string): BuildView {
  const key = String(nodeId);
  const notes: Record<string, string> = {};
  for (const [id, note] of Object.entries(build.node_notes)) {
    if (id !== key) {
      notes[id] = note;
    }
  }
  if (text.trim() !== "") {
    notes[key] = text;
  }
  return { ...build, node_notes: notes };
}

export {
  setNodeAttribute,
  setNodeNote,
  setNodeTattoo,
  withAttributes,
  withoutUnallocatedAttributes,
};
