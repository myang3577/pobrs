// Props are readonly at the interface level.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BreakdownView, BuildView, TreeGraphView } from "../../../../backend/types";
import { BreakdownRadius } from "./BreakdownRadius";
import { BreakdownTableBody } from "./BreakdownTableBody";
import type { JSX } from "react";
import { TextSpans } from "./TextSpans";
import { spanText } from "./span-text";
import { withKeys } from "../../../../shared/with-keys";

interface BreakdownTextProps {
  readonly breakdown: BreakdownView;
  readonly build?: BuildView | undefined;
  readonly tree?: TreeGraphView | undefined;
}

const NONE = 0;

/** The text lines and tables of a breakdown, as upstream shows them. */
function BreakdownText({ breakdown, build, tree }: BreakdownTextProps): JSX.Element {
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
      {withKeys(breakdown.tables, (table) => table.columns.map((col) => col.label).join("|")).map(
        ({ item, key }) => (
          <BreakdownTableBody key={key} table={item} build={build} tree={tree} />
        ),
      )}
    </>
  );
}

export { BreakdownText };
