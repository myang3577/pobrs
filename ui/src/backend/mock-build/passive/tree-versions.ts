// The mock implements the async IpcClient interface without waiting.
/* oxlint-disable typescript/require-await */

import type { TreeSpecCommands } from "../../types/tree/specs";

/** The demo backend has one tree for each game, so the version drop-down has nothing to convert. */
const TREE_VERSION_MOCK_COMMANDS: Pick<
  TreeSpecCommands,
  "convertAllTreeSpecs" | "convertTreeSpec"
> = {
  convertAllTreeSpecs: async () => {
    throw new Error("The demo backend has one tree version.");
  },
  convertTreeSpec: async () => {
    throw new Error("The demo backend has one tree version.");
  },
};

export { TREE_VERSION_MOCK_COMMANDS };
