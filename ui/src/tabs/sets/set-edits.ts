// The edits of the tree, item, skill, and config sets of the active build.

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, DuplicateSetInput, IpcClient, SetKind } from "../../backend/types";

type EditFn = (action: () => Promise<BuildView>) => Promise<boolean>;

interface SetEdits {
  readonly handleCreateSet: (
    kind: SetKind,
    title: string | null,
    activate: boolean,
  ) => Promise<boolean>;
  readonly handleDeleteSet: (kind: SetKind, setId: number) => Promise<boolean>;
  readonly handleDuplicateSet: (input: DuplicateSetInput) => Promise<boolean>;
  readonly handleMoveSet: (kind: SetKind, from: number, to: number) => Promise<boolean>;
  readonly handleRenameSet: (kind: SetKind, setId: number, title: string) => Promise<boolean>;
  readonly handleSetActiveConfigSet: (setId: number) => Promise<boolean>;
  readonly handleSetActiveItemSet: (setId: number) => Promise<boolean>;
  readonly handleSetActiveSkillSet: (setId: number) => Promise<boolean>;
  readonly handleSetActiveSpec: (specIndex: number) => Promise<boolean>;
}

function createSetEdits(client: IpcClient, edit: EditFn): SetEdits {
  return {
    handleCreateSet: async (kind, title, activate) =>
      edit(async () => client.createSet(kind, title, activate)),
    handleDeleteSet: async (kind, setId) => edit(async () => client.deleteSet(kind, setId)),
    handleDuplicateSet: async (input) => edit(async () => client.duplicateSet(input)),
    handleMoveSet: async (kind, from, to) => edit(async () => client.moveSet(kind, from, to)),
    handleRenameSet: async (kind, setId, title) =>
      edit(async () => client.renameSet(kind, setId, title)),
    handleSetActiveConfigSet: async (setId) => edit(async () => client.setActiveConfigSet(setId)),
    handleSetActiveItemSet: async (setId) => edit(async () => client.setActiveItemSet(setId)),
    handleSetActiveSkillSet: async (setId) => edit(async () => client.setActiveSkillSet(setId)),
    handleSetActiveSpec: async (specIndex) => edit(async () => client.setActiveSpec(specIndex)),
  };
}

export { createSetEdits };
export type { SetEdits };
