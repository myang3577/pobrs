// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { CompareCalcRow, CompareCalcSection } from "./calc-rows";
import { CompareCalcsTable } from "./CompareCalcsTable";
import type { JSX } from "react";
import type { RowHover } from "./CompareCalcsTable";
import { TextSpans } from "../../calcs/sections/breakdown/TextSpans";

interface CompareCalcsSectionsProps extends RowHover {
  readonly sections: readonly CompareCalcSection[];
  readonly pinned: CompareCalcRow | undefined;
}

const NONE = 0;

/**
 * The section cards of both builds. The header of each part shows the summary of each build when
 * the part has one, as upstream draws `extra`.
 */
function CompareCalcsSections({
  sections,
  pinned,
  onHover,
  onHoverEnd,
  onPin,
}: CompareCalcsSectionsProps): JSX.Element {
  return (
    <div className="calc-sections">
      {sections.map((section) => (
        <div key={section.id} className="calc-card calc-section">
          {section.subSections.map((sub) => (
            <section key={sub.label} aria-label={sub.label}>
              <h3 className="stat-group-title">{sub.label}:</h3>{" "}
              {(sub.primaryExtra.length > NONE || sub.comparedExtra.length > NONE) && (
                <span className="calc-extra">
                  <TextSpans spans={sub.primaryExtra} /> | <TextSpans spans={sub.comparedExtra} />
                </span>
              )}
              <CompareCalcsTable
                rows={sub.rows}
                pinned={pinned}
                onHover={onHover}
                onHoverEnd={onHoverEnd}
                onPin={onPin}
              />
            </section>
          ))}
        </div>
      ))}
    </div>
  );
}

export { CompareCalcsSections };
