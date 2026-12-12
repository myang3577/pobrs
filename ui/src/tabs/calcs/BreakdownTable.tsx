// Props arrays are readonly at the interface level.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { MOD_TYPE_LABEL, formatEntryValue } from "./breakdown-format";
import type { BreakdownEntry } from "../../backend/types";
import type { JSX } from "react";
import { withKeys } from "../../shared/with-keys";

interface BreakdownTableProps {
  readonly title: string;
  readonly entries: readonly BreakdownEntry[];
}

function entryKey(entry: BreakdownEntry): string {
  return `${entry.mod_type}:${entry.mod_name}:${entry.source}:${entry.value}`;
}

/** Grouped table of primary or supporting modifier contributors for one stat. */
function BreakdownTable({ title, entries }: BreakdownTableProps): JSX.Element {
  return (
    <div className="breakdown-group">
      <h4>{title}</h4>
      <table className="breakdown-table">
        <thead>
          <tr>
            <th scope="col">Type</th>
            <th scope="col">Modifier</th>
            <th scope="col">Value</th>
            <th scope="col">Source</th>
          </tr>
        </thead>
        <tbody>
          {withKeys(entries, entryKey).map(({ item, key }) => (
            <tr key={key}>
              <td>
                <span className="breakdown-badge" data-mod-type={item.mod_type}>
                  {MOD_TYPE_LABEL[item.mod_type]}
                </span>
              </td>
              <td>{item.mod_name}</td>
              <td className="breakdown-value">{formatEntryValue(item.mod_type, item.value)}</td>
              <td className="breakdown-source">{item.source}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

export { BreakdownTable };
