// Validates the computed content of item cards at the IPC boundary.

// IPC payloads are read-only data; the rule still flags them.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ItemCardContent, ItemCardLine } from "../../types";
import {
  expectArray,
  expectBoolean,
  expectNullableNumber,
  expectRecord,
  expectString,
  invalidResponse,
  parseStringArray,
} from "../primitives";

const SECTIONS: readonly ItemCardLine["section"][] = ["enchant", "implicit", "explicit"];
const KINDS: readonly ItemCardLine["kind"][] = [
  "crafted",
  "enchant",
  "explicit",
  "fractured",
  "implicit",
  "rune",
];

function parseOneOf<Value extends string>(
  values: readonly Value[],
  value: unknown,
  command: string,
): Value {
  const found = values.find((entry) => entry === value);
  if (found === undefined) {
    throw invalidResponse(command, `expected one of ${values.join(", ")}`);
  }
  return found;
}

function parseLine(value: unknown, command: string): ItemCardLine {
  const obj = expectRecord(value, command, "item card line");
  return {
    disabled: expectBoolean(obj, "disabled", command),
    kind: parseOneOf(KINDS, obj["kind"], command),
    range_text: expectString(obj, "range_text", command),
    section: parseOneOf(SECTIONS, obj["section"], command),
    source: expectNullableNumber(obj, "source", command),
    supported: expectBoolean(obj, "supported", command),
    text: expectString(obj, "text", command),
  };
}

function parseItemCard(value: unknown, command: string): ItemCardContent {
  const obj = expectRecord(value, command, "item card");
  return {
    lines: expectArray(obj, "lines", command).map((line) => parseLine(line, command)),
    properties: expectArray(obj, "properties", command).map((entry) => {
      const property = expectRecord(entry, command, "item card property");
      return {
        label: expectString(property, "label", command),
        modified: expectBoolean(property, "modified", command),
        value: expectString(property, "value", command),
      };
    }),
    requirements: parseStringArray(obj, "requirements", command),
    usage: expectArray(obj, "usage", command).map((entry) => {
      const line = expectRecord(entry, command, "item card usage line");
      return {
        modified: expectBoolean(line, "modified", command),
        text: expectString(line, "text", command),
      };
    }),
  };
}

function parseItemCards(
  value: unknown,
  command: string,
): Readonly<Record<string, ItemCardContent>> {
  const entries = Object.entries(expectRecord(value, command, "item_cards"));
  return Object.fromEntries(entries.map(([id, card]) => [id, parseItemCard(card, command)]));
}

export { parseItemCard, parseItemCards };
