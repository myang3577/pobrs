// Props are readonly at the interface level.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, CellBreakdown, TreeGraphView } from "../../../../backend/types";
import { BreakdownTableBody } from "./BreakdownTableBody";
import { BreakdownText } from "./BreakdownText";
import type { JSX } from "react";
import { withKeys } from "../../../../shared/with-keys";

interface CellBreakdownPartsProps {
  readonly breakdown: CellBreakdown;
  readonly build?: BuildView | undefined;
  readonly tree?: TreeGraphView | undefined;
}

/** The parts of the breakdown of a Calcs cell: the breakdown lines and the modifier tables. */
function CellBreakdownParts({ breakdown, build, tree }: CellBreakdownPartsProps): JSX.Element {
  return (
    <>
      {withKeys(breakdown.parts, (part) => part.label ?? "").map(({ item, key }) => (
        <div key={key} className="calc-breakdown-part">
          {item.breakdown !== undefined && (
            <BreakdownText breakdown={item.breakdown} build={build} tree={tree} />
          )}
          {item.mod_table !== undefined && (
            <BreakdownTableBody table={item.mod_table} build={build} tree={tree} />
          )}
        </div>
      ))}
    </>
  );
}

export { CellBreakdownParts };
