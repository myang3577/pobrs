// The mutable client and runner types are idiomatic here.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, IpcClient, PassiveAttribute } from "../../backend/types";
import type { AttributeChoices } from "./use-attribute-choice";

/** The edits of the choices on passive tree nodes. */
interface TreeChoiceEdits {
  readonly handleSetNodeAttribute: (
    nodeId: number,
    attribute: PassiveAttribute,
  ) => Promise<boolean>;
  readonly handleSetPathAttribute: (attribute: PassiveAttribute) => Promise<boolean>;
}

function createTreeChoiceEdits(
  client: IpcClient,
  edit: (action: () => Promise<BuildView>) => Promise<boolean>,
): TreeChoiceEdits {
  return {
    handleSetNodeAttribute: async (nodeId, attribute) =>
      edit(async () => client.setNodeAttribute(nodeId, attribute)),
    handleSetPathAttribute: async (attribute) =>
      edit(async () => client.setPathAttribute(attribute)),
  };
}

/** The attribute choices of a `PoE` 2 build. */
function attributeChoicesOf(
  build: BuildView | undefined,
  edits: TreeChoiceEdits,
): AttributeChoices | undefined {
  if (build?.game !== "poe2") {
    return undefined;
  }
  return {
    onNodeAttribute: (nodeId, attribute) => {
      void edits.handleSetNodeAttribute(nodeId, attribute);
    },
    onPathAttribute: (attribute) => {
      void edits.handleSetPathAttribute(attribute);
    },
    pathAttribute: build.path_attribute,
  };
}

export { attributeChoicesOf, createTreeChoiceEdits };
export type { TreeChoiceEdits };
