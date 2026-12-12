// Props arrays are readonly at the interface level.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BreakdownComponent } from "../../backend/types";
import type { JSX } from "react";
import { formatComponentValue } from "./breakdown-format";
import { withKeys } from "../../shared/with-keys";

interface ComponentsTableProps {
  readonly components: readonly BreakdownComponent[];
}

function componentKey(component: BreakdownComponent): string {
  return `${component.label}:${component.unit}:${component.value}:${component.detail ?? ""}`;
}

/** Inputs and intermediate values of a composite stat formula. */
function ComponentsTable({ components }: ComponentsTableProps): JSX.Element {
  return (
    <div className="breakdown-group">
      <h4>Formula components</h4>
      <table className="breakdown-table" aria-label="Formula components">
        <thead>
          <tr>
            <th scope="col">Component</th>
            <th scope="col">Value</th>
            <th scope="col">Detail</th>
          </tr>
        </thead>
        <tbody>
          {withKeys(components, componentKey).map(({ item, key }) => (
            <tr key={key}>
              <td>{item.label}</td>
              <td className="breakdown-value">{formatComponentValue(item.unit, item.value)}</td>
              <td className="breakdown-source">{item.detail ?? ""}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

export { ComponentsTable };
