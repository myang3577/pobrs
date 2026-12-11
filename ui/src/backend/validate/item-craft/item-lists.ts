// Validators of the item lists and of the item ranking.

import { expectNullableString, expectRecord, expectString, invalidResponse } from "../primitives";
import type { RareItemOption } from "../../types";

function expectList(value: unknown, command: string): readonly unknown[] {
  if (!Array.isArray(value)) {
    throw invalidResponse(command, "expected an array");
  }
  return value;
}

/** Validates the response of `list_rares`. */
function parseRareItems(value: unknown, command: string): readonly RareItemOption[] {
  return expectList(value, command).map((entry) => {
    const obj = expectRecord(entry, command, "rare item");
    return {
      base_name: expectString(obj, "base_name", command),
      default_slot: expectNullableString(obj, "default_slot", command),
      item_type: expectString(obj, "item_type", command),
      name: expectString(obj, "name", command),
      raw: expectString(obj, "raw", command),
    };
  });
}

/** Validates the response of `rank_items`. */
function parseRanking(value: unknown, command: string): readonly (number | null)[] {
  return expectList(value, command).map((entry) => {
    if (entry !== null && typeof entry !== "number") {
      throw invalidResponse(command, "expected numbers");
    }
    return entry;
  });
}

export { parseRanking, parseRareItems };
