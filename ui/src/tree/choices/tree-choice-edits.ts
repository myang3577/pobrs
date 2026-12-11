// The mutable client and runner types are idiomatic here.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, IpcClient, NodeDiffPreview, PassiveAttribute } from "../../backend/types";
import type { AttributeChoices } from "./use-attribute-choice";
import type { TattooChoices } from "./use-tattoo-choice";

const NONE = 0;

/** The choices that the nodes of the game of the build offer. */
interface NodeChoices {
  readonly attributes?: AttributeChoices | undefined;
  readonly tattoos?: TattooChoices | undefined;
}

/** The edits and previews of the choices on passive tree nodes. */
interface TreeChoiceEdits {
  readonly handlePreviewTattoo: (nodeId: number, name: string) => Promise<NodeDiffPreview>;
  readonly handleRemoveAllTattoos: () => Promise<boolean>;
  readonly handleSetNodeAttribute: (
    nodeId: number,
    attribute: PassiveAttribute,
  ) => Promise<boolean>;
  readonly handleSetNodeTattoo: (nodeId: number, name: string | null) => Promise<boolean>;
  readonly handleSetPathAttribute: (attribute: PassiveAttribute) => Promise<boolean>;
}

function createTreeChoiceEdits(
  client: IpcClient,
  edit: (action: () => Promise<BuildView>) => Promise<boolean>,
): TreeChoiceEdits {
  return {
    handlePreviewTattoo: async (nodeId, name) => client.previewNodeTattoo(nodeId, name),
    handleRemoveAllTattoos: async () => edit(async () => client.removeAllTattoos()),
    handleSetNodeAttribute: async (nodeId, attribute) =>
      edit(async () => client.setNodeAttribute(nodeId, attribute)),
    handleSetNodeTattoo: async (nodeId, name) =>
      edit(async () => client.setNodeTattoo(nodeId, name)),
    handleSetPathAttribute: async (attribute) =>
      edit(async () => client.setPathAttribute(attribute)),
  };
}

function attributeChoicesOf(build: BuildView, edits: TreeChoiceEdits): AttributeChoices {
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

function tattooChoicesOf(build: BuildView, edits: TreeChoiceEdits): TattooChoices {
  return {
    onSetTattoo: (nodeId, name) => {
      void edits.handleSetNodeTattoo(nodeId, name);
    },
    previewTattoo: edits.handlePreviewTattoo,
    used: build.node_overrides.filter((entry) => !entry.name.includes("Runegraft")).length,
  };
}

/** The choices of the build: attributes in `PoE` 2, tattoos in `PoE` 1. */
function nodeChoicesOf(build: BuildView | undefined, edits: TreeChoiceEdits): NodeChoices {
  if (build === undefined) {
    return {};
  }
  if (build.game === "poe2") {
    return { attributes: attributeChoicesOf(build, edits) };
  }
  return { tattoos: tattooChoicesOf(build, edits) };
}

/** Removes the tattoos of a `PoE` 1 build. `undefined` when it has none. */
function removeTattoosOf(
  build: BuildView | undefined,
  edits: TreeChoiceEdits,
): (() => void) | undefined {
  if (build?.game !== "poe1" || build.node_overrides.length === NONE) {
    return undefined;
  }
  return () => {
    void edits.handleRemoveAllTattoos();
  };
}

export { createTreeChoiceEdits, nodeChoicesOf, removeTattoosOf };
export type { NodeChoices, TreeChoiceEdits };
