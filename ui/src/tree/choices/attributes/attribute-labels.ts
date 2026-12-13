// Sets of IDs are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { AttributeOptionView, PassiveAttribute } from "../../../backend/types";

const NONE = 0;
const NOT_FOUND = -1;
const NEXT = 1;

/** The display name of each attribute option, which is also the name of a node that gives it. */
const ATTRIBUTE_LABELS: Readonly<Record<PassiveAttribute, string>> = {
  cost_efficiency: "Cost Efficiency",
  damage: "Damage",
  defences: "Defences",
  dexterity: "Dexterity",
  intelligence: "Intelligence",
  strength: "Strength",
};

/** The attribute options that a build with the `allocated` nodes can choose, in upstream order. */
function unlockedAttributes(
  options: readonly AttributeOptionView[] | undefined,
  allocated: ReadonlySet<number>,
): readonly PassiveAttribute[] {
  return (options ?? [])
    .filter(
      (option) =>
        option.unlocked_by.length === NONE || option.unlocked_by.some((id) => allocated.has(id)),
    )
    .map((option) => option.attribute);
}

/**
 * The option after the one that a node with the name `name` gives, or `undefined` when the node
 * gives none (`PassiveSpec:GetNextAttributeIndexForNodeId`). After the last option comes the first.
 */
function nextAttribute(
  unlocked: readonly PassiveAttribute[],
  name: string,
): PassiveAttribute | undefined {
  const index = unlocked.findIndex((attribute) => ATTRIBUTE_LABELS[attribute] === name);
  if (index === NOT_FOUND) {
    return undefined;
  }
  return unlocked[index + NEXT] ?? unlocked[NONE];
}

export { ATTRIBUTE_LABELS, nextAttribute, unlockedAttributes };
