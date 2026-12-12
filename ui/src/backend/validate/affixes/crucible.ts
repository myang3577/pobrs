import { expectArray, expectRecord, expectString, invalidResponse } from "../primitives";
import type { CrucibleNode } from "../../types/affixes";

const COMMAND = "crucible_nodes";
const NODE_COUNT = 5;
const NO_NODES = 0;

function parseCrucibleNodes(value: unknown): readonly CrucibleNode[] {
  if (!Array.isArray(value) || (value.length > NO_NODES && value.length !== NODE_COUNT)) {
    throw invalidResponse(COMMAND, "expected zero or five Crucible nodes");
  }
  return value.map((entry: unknown) => {
    const node = expectRecord(entry, COMMAND, "Crucible node");
    return {
      options: expectArray(node, "options", COMMAND).map((optionValue) => {
        const option = expectRecord(optionValue, COMMAND, "Crucible modifier");
        return {
          id: expectString(option, "id", COMMAND),
          label: expectString(option, "label", COMMAND),
        };
      }),
      selected: expectString(node, "selected", COMMAND),
    };
  });
}

export { parseCrucibleNodes };
