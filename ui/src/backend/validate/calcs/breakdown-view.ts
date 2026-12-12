import type { BreakdownTableView, BreakdownView, TextSpan } from "../../types/calcs";
import {
  expectArray,
  expectNullableNumber,
  expectNullableString,
  expectRecord,
  invalidResponse,
} from "../primitives";
import { parseSpan } from "./sections";

function parseSpanList(value: unknown, command: string, field: string): readonly TextSpan[] {
  if (!Array.isArray(value)) {
    throw invalidResponse(command, `expected '${field}' to be an array`);
  }
  return value.map((span: unknown) => parseSpan(span, command, field));
}

function parseTable(value: unknown, command: string): BreakdownTableView {
  const obj = expectRecord(value, command, "breakdown table");
  return {
    columns: expectArray(obj, "columns", command).map((column) => {
      if (typeof column !== "string") {
        throw invalidResponse(command, "expected 'columns' to be strings");
      }
      return column;
    }),
    footer: expectNullableString(obj, "footer", command),
    label: expectNullableString(obj, "label", command),
    rows: expectArray(obj, "rows", command).map((row) => {
      if (!Array.isArray(row)) {
        throw invalidResponse(command, "expected 'rows' to be arrays");
      }
      return row.map((cell: unknown) => parseSpanList(cell, command, "rows"));
    }),
  };
}

/** Validates an optional breakdown of a cell of the Calcs tab. */
function parseBreakdownView(value: unknown, command: string): BreakdownView | undefined {
  if (value === null || value === undefined) {
    return undefined;
  }
  const obj = expectRecord(value, command, "breakdown");
  return {
    lines: expectArray(obj, "lines", command).map((line) => parseSpanList(line, command, "lines")),
    radius: expectNullableNumber(obj, "radius", command),
    tables: expectArray(obj, "tables", command).map((table) => parseTable(table, command)),
  };
}

export { parseBreakdownView };
