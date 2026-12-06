// Props arrays are readonly at the interface level.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { FullDpsSkillRow } from "../../../backend/types";
import type { JSX } from "react";
import { formatPlainNumber } from "../breakdown-format";
import { formatStat } from "../../../stats/format";
import { withKeys } from "../../with-keys";

interface FullDpsSkillsTableProps {
  readonly rows: readonly FullDpsSkillRow[];
}

const FIRST = 1;

function rowKey(row: FullDpsSkillRow): string {
  return `${row.group_index}:${row.skill_name}`;
}

/** Collapsible table of the contribution of each skill included in Full DPS. */
function FullDpsSkillsTable({ rows }: FullDpsSkillsTableProps): JSX.Element {
  return (
    <details className="full-dps-skills" open>
      <summary>Full DPS Skills</summary>
      <table className="breakdown-table" aria-label="Full DPS Skills">
        <thead>
          <tr>
            <th scope="col">Group</th>
            <th scope="col">Skill</th>
            <th scope="col">Count</th>
            <th scope="col">Hit DPS</th>
            <th scope="col">DoT DPS</th>
            <th scope="col">Combined DPS</th>
            <th scope="col">Share</th>
          </tr>
        </thead>
        <tbody>
          {withKeys(rows, rowKey).map(({ item, key }) => (
            <tr key={key}>
              <td>{`${item.group_index + FIRST}: ${item.group_label}`}</td>
              <td>{item.skill_name}</td>
              <td className="breakdown-value">{formatPlainNumber(item.count)}</td>
              <td className="breakdown-value">{formatStat(item.hit_dps, "dec1")}</td>
              <td className="breakdown-value">{formatStat(item.dot_dps, "dec1")}</td>
              <td className="breakdown-value">{formatStat(item.combined_dps, "dec1")}</td>
              <td className="breakdown-value">{formatStat(item.share_percent, "percent")}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </details>
  );
}

export { FullDpsSkillsTable };
