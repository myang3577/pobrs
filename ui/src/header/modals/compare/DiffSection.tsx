// Zero is the count of an empty section.
/* oxlint-disable eslint/no-magic-numbers */

import type { BuildDiff, SkillGroupDiff } from "../../../backend/types";
import type { DiffTableData, SectionName } from "./diff-text";
import {
  KIND_LABELS,
  configTable,
  gemText,
  groupFlags,
  itemsTable,
  statsTable,
  treeLines,
} from "./diff-text";
import type { JSX } from "react";

const NO_DIFFERENCES = <p className="muted">No structural differences</p>;

function renderTable({ emptyMessage, label, headers, rows }: DiffTableData): JSX.Element {
  if (rows.length === 0) {
    return <p className="muted">{emptyMessage}</p>;
  }
  return (
    <table className="compare-table" aria-label={label}>
      <thead>
        <tr>
          {headers.map((header) => (
            <th key={header} scope="col">
              {header}
            </th>
          ))}
        </tr>
      </thead>
      <tbody>
        {rows.map((row) => (
          <tr key={row.key} data-kind={row.kind}>
            {row.cells.map((cell, column) => (
              // A cell keeps its column, so the column is its identity.
              // oxlint-disable-next-line react/no-array-index-key
              <td key={column}>{cell}</td>
            ))}
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function renderTree(diff: BuildDiff): JSX.Element {
  const lines = treeLines(diff.tree);
  if (lines.length === 0) {
    return NO_DIFFERENCES;
  }
  return (
    <>
      <ul aria-label="Tree differences">
        {lines.map((line) => (
          <li key={line}>{line}</li>
        ))}
      </ul>
      <p className="muted">{diff.tree.shared_node_count} nodes in both trees</p>
    </>
  );
}

function renderGroup(group: SkillGroupDiff): JSX.Element {
  const flags = groupFlags(group);
  return (
    <li key={group.index} data-kind={group.kind}>
      <strong>
        {group.index}. {group.label}
      </strong>{" "}
      <span className="muted">{KIND_LABELS[group.kind]}</span>
      {flags !== "" && <div>{flags}</div>}
      {group.gem_diffs.length > 0 && (
        <ul>
          {group.gem_diffs.map((gem, index) => (
            // Duplicate gem names in one socket group are valid and ordered deterministically.
            // oxlint-disable-next-line react/no-array-index-key
            <li key={`${gem.name}-${index}`} data-kind={gem.kind}>
              {gemText(gem)}
            </li>
          ))}
        </ul>
      )}
    </li>
  );
}

function renderSkills(diff: BuildDiff): JSX.Element {
  if (diff.skills.length === 0) {
    return NO_DIFFERENCES;
  }
  return (
    <ul className="compare-skills" aria-label="Skill differences">
      {diff.skills.map((group) => renderGroup(group))}
    </ul>
  );
}

const RENDERERS: Readonly<Record<SectionName, (diff: BuildDiff, name: string) => JSX.Element>> = {
  Config: (diff, name) => renderTable(configTable(diff, name)),
  Items: (diff, name) => renderTable(itemsTable(diff, name)),
  Skills: (diff) => renderSkills(diff),
  Stats: (diff, name) => renderTable(statsTable(diff, name)),
  Tree: (diff) => renderTree(diff),
};

interface DiffSectionProps {
  readonly diff: BuildDiff;
  /** Name of the saved build, the target of the diff. */
  readonly name: string;
  readonly section: SectionName;
}

/** The entries of one section of a build diff, or a message when it has none. */
function DiffSection({ diff, name, section }: DiffSectionProps): JSX.Element {
  return RENDERERS[section](diff, name);
}

export { DiffSection };
