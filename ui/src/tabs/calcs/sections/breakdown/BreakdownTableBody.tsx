// Props are readonly at the interface level.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BreakdownTableView } from "../../../../backend/types/calcs";
import type { JSX } from "react";
import { TextSpans } from "../TextSpans";
import { spanText } from "../span-text";
import { withKeys } from "../../../../shared/with-keys";

/** A table of a breakdown, as upstream shows it. */
function BreakdownTableBody({ table }: { readonly table: BreakdownTableView }): JSX.Element {
  return (
    <div className="breakdown-group">
      {table.label !== null && <h4>{table.label}:</h4>}
      <table className="breakdown-table">
        <thead>
          <tr>
            {withKeys(table.columns, (column) => column).map(({ item, key }) => (
              <th key={key} scope="col">
                {item}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {withKeys(table.rows, (row) => row.map((cell) => spanText(cell)).join("|")).map(
            ({ item, key }) => (
              <tr key={key}>
                {withKeys(item, spanText).map((cell) => (
                  <td key={cell.key}>
                    <TextSpans spans={cell.item} />
                  </td>
                ))}
              </tr>
            ),
          )}
        </tbody>
      </table>
      {table.footer !== null && <p className="breakdown-footer">{table.footer}</p>}
    </div>
  );
}

export { BreakdownTableBody };
