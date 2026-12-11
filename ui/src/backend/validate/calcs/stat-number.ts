import type { NonFiniteKind, StatNumber } from "../../types";
import type { JsonObject } from "../primitives";
import { expectNumber } from "../primitives";

const NON_FINITE_KINDS: ReadonlySet<unknown> = new Set(["-inf", "inf", "nan"]);

function isNonFiniteKind(value: unknown): value is NonFiniteKind {
  return NON_FINITE_KINDS.has(value);
}

function expectStatNumber(obj: JsonObject, key: string, command: string): StatNumber {
  const value = obj[key];
  if (isNonFiniteKind(value)) {
    return value;
  }
  return expectNumber(obj, key, command);
}

export { expectStatNumber, isNonFiniteKind };
