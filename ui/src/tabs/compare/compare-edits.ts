// The copies from a compared build to the active build: "Copy tree", "Copy and use", the item
// Copies, and "Copy Config from Compare Build" of upstream `CompareTab.lua`.

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, ComparedItemPlace, IpcClient } from "../../backend/types";

type EditFn = (action: () => Promise<BuildView>) => Promise<boolean>;

interface CompareEdits {
  /** Copies the active tree spec of the compared build at `index`. `activate` also uses it. */
  readonly handleCopyComparedSpec: (index: number, activate: boolean) => Promise<boolean>;
  /** Copies an item of the compared build at `index`. `equip` also equips it. */
  readonly handleCopyComparedItem: (
    index: number,
    place: ComparedItemPlace,
    equip: boolean,
  ) => Promise<boolean>;
  readonly handleCopyComparedConfig: (index: number) => Promise<boolean>;
}

function createCompareEdits(client: IpcClient, edit: EditFn): CompareEdits {
  return {
    handleCopyComparedConfig: async (index) => edit(async () => client.copyComparedConfig(index)),
    handleCopyComparedItem: async (index, place, equip) =>
      edit(async () => client.copyComparedItem(index, place, equip)),
    handleCopyComparedSpec: async (index, activate) =>
      edit(async () => client.copyComparedSpec(index, activate)),
  };
}

export { createCompareEdits };
export type { CompareEdits };
