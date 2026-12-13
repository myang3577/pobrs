// The mutable client and runner types are idiomatic here.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  BuildView,
  ClassChangeInput,
  IpcClient,
  NodeDiffPreview,
  NodeVariantInput,
  PassiveAttribute,
} from "../../backend/types";
import type { AttributeChoices } from "./attributes/use-attribute-choice";
import type { ClassChoices } from "./class-click";
import type { NoteChoices } from "./notes/use-node-note";
import type { TattooChoices } from "./tattoos/use-tattoo-choice";
import type { VariantChoices } from "./variants/use-variant-choice";
import { chosenVariants } from "./variants/variant-visibility";

const NONE = 0;

/** The choices that the nodes of the game of the build offer. */
interface NodeChoices {
  readonly attributes?: AttributeChoices | undefined;
  readonly classes?: ClassChoices | undefined;
  readonly tattoos?: TattooChoices | undefined;
  readonly variants?: VariantChoices | undefined;
  /** The `PoE` 2 build notes of the nodes. */
  readonly notes?: NoteChoices | undefined;
}

/** The edits and previews of the choices on passive tree nodes. */
interface TreeChoiceEdits {
  readonly handleChangeClass: (input: ClassChangeInput) => Promise<boolean>;
  readonly handlePreviewTattoo: (nodeId: number, name: string) => Promise<NodeDiffPreview>;
  readonly handleRemoveAllTattoos: () => Promise<boolean>;
  readonly handleSetNodeAttribute: (
    nodeId: number,
    attribute: PassiveAttribute,
  ) => Promise<boolean>;
  readonly handleSetNodeTattoo: (nodeId: number, name: string | null) => Promise<boolean>;
  readonly handleSetNodeNote: (nodeId: number, text: string) => Promise<boolean>;
  readonly handleSetNodeVariant: (input: NodeVariantInput) => Promise<boolean>;
  readonly handleSetPathAttribute: (attribute: PassiveAttribute) => Promise<boolean>;
  readonly handleSetSecondaryAscendancy: (id: number, nodeId: number | null) => Promise<boolean>;
}

function createTreeChoiceEdits(
  client: IpcClient,
  edit: (action: () => Promise<BuildView>) => Promise<boolean>,
): TreeChoiceEdits {
  return {
    handleChangeClass: async (input) => edit(async () => client.changeClass(input)),
    handlePreviewTattoo: async (nodeId, name) => client.previewNodeTattoo(nodeId, name),
    handleRemoveAllTattoos: async () => edit(async () => client.removeAllTattoos()),
    handleSetNodeAttribute: async (nodeId, attribute) =>
      edit(async () => client.setNodeAttribute(nodeId, attribute)),
    handleSetNodeNote: async (nodeId, text) => edit(async () => client.setNodeNote(nodeId, text)),
    handleSetNodeTattoo: async (nodeId, name) =>
      edit(async () => client.setNodeTattoo(nodeId, name)),
    handleSetNodeVariant: async (input) => edit(async () => client.setNodeVariant(input)),
    handleSetPathAttribute: async (attribute) =>
      edit(async () => client.setPathAttribute(attribute)),
    handleSetSecondaryAscendancy: async (id, nodeId) =>
      edit(async () => client.setSecondaryAscendancy(id, nodeId)),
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

function variantChoicesOf(build: BuildView, edits: TreeChoiceEdits): VariantChoices {
  return {
    chosen: chosenVariants(build.node_overrides),
    onChoose: (input) => {
      void edits.handleSetNodeVariant(input);
    },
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

function noteChoicesOf(build: BuildView, edits: TreeChoiceEdits): NoteChoices {
  return {
    notes: build.node_notes,
    onSetNote: (nodeId, text) => {
      void edits.handleSetNodeNote(nodeId, text);
    },
  };
}

function classChoicesOf(
  build: BuildView,
  edits: TreeChoiceEdits,
  onChangeClass: ClassChoices["onChangeClass"],
): ClassChoices {
  return {
    ascendancyName: build.ascend_class_name,
    className: build.class_name,
    onChangeClass,
    onSelectBloodline: (id, nodeId) => {
      void edits.handleSetSecondaryAscendancy(id, nodeId);
    },
    secondaryAscendancy: build.secondary_ascendancy,
  };
}

/**
 * The choices of the build. Only `PoE` 2 has attribute and variant nodes, and only `PoE` 1 has
 * tattoos.
 */
function nodeChoicesOf(
  build: BuildView | undefined,
  edits: TreeChoiceEdits,
  onChangeClass: ClassChoices["onChangeClass"],
): NodeChoices {
  if (build === undefined) {
    return {};
  }
  const classes = classChoicesOf(build, edits, onChangeClass);
  if (build.game === "poe2") {
    return {
      attributes: attributeChoicesOf(build, edits),
      classes,
      notes: noteChoicesOf(build, edits),
      variants: variantChoicesOf(build, edits),
    };
  }
  return { classes, tattoos: tattooChoicesOf(build, edits) };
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
