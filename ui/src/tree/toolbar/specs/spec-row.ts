import type { TreeSpecRow } from "../../../backend/types/tree/specs";

/** The class of the spec: its ascendancy, or its class without one. */
function classLabelOf(row: TreeSpecRow): string {
  return row.ascendancy_name ?? row.class_name;
}

/** The version prefix of a spec of an older tree, like upstream `TreeTab:GetSpecList`. */
function versionPrefixOf(row: TreeSpecRow): string {
  if (row.version_is_latest) {
    return "";
  }
  return `[${row.version}] `;
}

/** A row of upstream `PassiveSpecListControl`: `[3.27] Title (Ascendancy, 98 points)`. */
function specRowText(row: TreeSpecRow): string {
  return `${versionPrefixOf(row)}${row.title} (${classLabelOf(row)}, ${row.points_used} points)`;
}

export { specRowText };
