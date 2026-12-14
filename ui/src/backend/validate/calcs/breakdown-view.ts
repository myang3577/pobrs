import type {
  BreakdownCellTooltip,
  BreakdownCellView,
  BreakdownColumnView,
  BreakdownTableView,
  BreakdownView,
  TextSpan,
} from "../../types/calcs";
import {
  expectArray,
  expectBoolean,
  expectNullableNumber,
  expectNullableString,
  expectNumber,
  expectRecord,
  expectString,
  invalidResponse,
  parseStringArray,
} from "../primitives";
import { parseSpan } from "./sections";

function parseSpanList(value: unknown, command: string, field: string): readonly TextSpan[] {
  if (!Array.isArray(value)) {
    throw invalidResponse(command, `expected '${field}' to be an array`);
  }
  return value.map((span: unknown) => parseSpan(span, command, field));
}

function parseTooltipByKind(
  obj: Readonly<Record<string, unknown>>,
  kind: string,
  command: string,
): BreakdownCellTooltip {
  if (kind === "lines") {
    return { kind, lines: parseStringArray(obj, "lines", command) };
  }
  if (kind === "item") {
    return { item_id: expectNumber(obj, "item_id", command), kind };
  }
  if (kind === "passive_node") {
    return { kind, node_id: expectNumber(obj, "node_id", command) };
  }
  throw invalidResponse(command, `unknown cell tooltip kind '${kind}'`);
}

function parseTooltip(value: unknown, command: string): BreakdownCellTooltip | undefined {
  if (value === null || value === undefined) {
    return undefined;
  }
  const obj = expectRecord(value, command, "cell tooltip");
  return parseTooltipByKind(obj, expectString(obj, "kind", command), command);
}

function parseColumn(value: unknown, command: string): BreakdownColumnView {
  const obj = expectRecord(value, command, "breakdown column");
  return {
    label: expectString(obj, "label", command),
    right: expectBoolean(obj, "right", command),
  };
}

function parseCell(value: unknown, command: string): BreakdownCellView {
  const obj = expectRecord(value, command, "breakdown cell");
  const tooltip = parseTooltip(obj["tooltip"], command);
  return {
    spans: parseSpanList(obj["spans"], command, "spans"),
    ...(tooltip !== undefined && { tooltip }),
  };
}

function parseTable(value: unknown, command: string): BreakdownTableView {
  const obj = expectRecord(value, command, "breakdown table");
  return {
    columns: expectArray(obj, "columns", command).map((column) => parseColumn(column, command)),
    footer: expectNullableString(obj, "footer", command),
    label: expectNullableString(obj, "label", command),
    rows: expectArray(obj, "rows", command).map((row) => {
      if (!Array.isArray(row)) {
        throw invalidResponse(command, "expected 'rows' to be arrays");
      }
      return row.map((cell: unknown) => parseCell(cell, command));
    }),
  };
}

/** Validates an optional breakdown table of a cell of the Calcs tab. */
function parseOptionalTable(value: unknown, command: string): BreakdownTableView | undefined {
  if (value === null || value === undefined) {
    return undefined;
  }
  return parseTable(value, command);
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

export { parseBreakdownView, parseOptionalTable };
