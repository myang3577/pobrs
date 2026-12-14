// Props are readonly at the interface level.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { BreakdownTable } from "../../BreakdownTable";
import { BreakdownText } from "./BreakdownText";
import type { CellBreakdown } from "../../../../backend/types";
import type { JSX } from "react";
import { withKeys } from "../../../../shared/with-keys";

const NONE = 0;

/** The parts of the breakdown of a Calcs cell: the breakdown lines and the modifier tables. */
function CellBreakdownParts({ breakdown }: { readonly breakdown: CellBreakdown }): JSX.Element {
  return (
    <>
      {withKeys(breakdown.parts, (part) => part.label ?? "").map(({ item, key }) => (
        <div key={key}>
          {item.breakdown !== undefined && <BreakdownText breakdown={item.breakdown} />}
          {item.mods.length > NONE && (
            <BreakdownTable title={item.label ?? "Modifiers"} entries={item.mods} />
          )}
        </div>
      ))}
    </>
  );
}

export { CellBreakdownParts };
