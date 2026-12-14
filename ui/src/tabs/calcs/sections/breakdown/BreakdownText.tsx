// Props are readonly at the interface level.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { BreakdownRadius } from "./BreakdownRadius";
import { BreakdownTableBody } from "./BreakdownTableBody";
import type { BreakdownView } from "../../../../backend/types";
import type { JSX } from "react";
import { TextSpans } from "../TextSpans";
import { spanText } from "../span-text";
import { withKeys } from "../../../../shared/with-keys";

const NONE = 0;

/** The text lines and tables of a breakdown, as upstream shows them. */
function BreakdownText({ breakdown }: { readonly breakdown: BreakdownView }): JSX.Element {
  return (
    <>
      {breakdown.lines.length > NONE && (
        <div className="breakdown-lines">
          {withKeys(breakdown.lines, spanText).map(({ item, key }) => (
            <div key={key}>
              <TextSpans spans={item} />
            </div>
          ))}
        </div>
      )}
      {breakdown.radius !== null && <BreakdownRadius radius={breakdown.radius} />}
      {withKeys(breakdown.tables, (table) => table.columns.join("|")).map(({ item, key }) => (
        <BreakdownTableBody key={key} table={item} />
      ))}
    </>
  );
}

export { BreakdownText };
