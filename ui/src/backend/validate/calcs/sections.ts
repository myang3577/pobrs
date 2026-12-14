import type {
  CalcCellView,
  CalcRowView,
  CalcSectionView,
  CalcSubSectionView,
  CalcsInspectView,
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
} from "../primitives";

function parseSpan(value: unknown, command: string, field: string): TextSpan {
  const span = expectRecord(value, command, field);
  return {
    color: expectNullableString(span, "color", command),
    text: expectString(span, "text", command),
  };
}

function parseSpans(
  obj: Readonly<Record<string, unknown>>,
  field: string,
  command: string,
): readonly TextSpan[] {
  return expectArray(obj, field, command).map((value) => parseSpan(value, command, field));
}

function parseCell(value: unknown, command: string): CalcCellView {
  const obj = expectRecord(value, command, "cell");
  return {
    id: expectNullableString(obj, "id", command),
    text: parseSpans(obj, "text", command),
  };
}

function parseRow(value: unknown, command: string): CalcRowView {
  const obj = expectRecord(value, command, "row");
  return {
    cells: expectArray(obj, "cells", command).map((cell) => parseCell(cell, command)),
    color: expectNullableString(obj, "color", command),
    label: expectNullableString(obj, "label", command),
  };
}

function parseSubSection(value: unknown, command: string): CalcSubSectionView {
  const obj = expectRecord(value, command, "sub section");
  const hasColWidth = obj["col_width"] !== undefined;
  return {
    ...(hasColWidth && { col_width: expectNullableNumber(obj, "col_width", command) }),
    collapsed: expectBoolean(obj, "collapsed", command),
    extra: parseSpans(obj, "extra", command),
    id: expectString(obj, "id", command),
    label: expectString(obj, "label", command),
    rows: expectArray(obj, "rows", command).map((row) => parseRow(row, command)),
  };
}

function parseSection(value: unknown, command: string): CalcSectionView {
  const obj = expectRecord(value, command, "section");
  const hasColor = obj["color"] !== undefined;
  return {
    ...(hasColor && { color: expectString(obj, "color", command) }),
    group: expectNumber(obj, "group", command),
    id: expectString(obj, "id", command),
    sub_sections: expectArray(obj, "sub_sections", command).map((sub) =>
      parseSubSection(sub, command),
    ),
    width: expectNumber(obj, "width", command),
  };
}

/** Validates the sections of `inspect_calcs`. */
function parseSections(
  obj: Readonly<Record<string, unknown>>,
  command: string,
): Pick<CalcsInspectView, "has_minion" | "sections"> {
  return {
    has_minion: expectBoolean(obj, "has_minion", command),
    sections: expectArray(obj, "sections", command).map((section) =>
      parseSection(section, command),
    ),
  };
}

export { parseSections, parseSpan };
