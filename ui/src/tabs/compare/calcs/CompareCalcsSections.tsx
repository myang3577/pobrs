// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { CompareCalcSection } from "./calc-rows";
import { CompareCalcsTable } from "./CompareCalcsTable";
import type { JSX } from "react";
import { TextSpans } from "../../calcs/sections/TextSpans";

interface CompareCalcsSectionsProps {
  readonly sections: readonly CompareCalcSection[];
  readonly primaryLabel: string;
  readonly comparedLabel: string;
}

/** The section cards of both builds, with the summary of each part for both builds. */
function CompareCalcsSections({
  sections,
  primaryLabel,
  comparedLabel,
}: CompareCalcsSectionsProps): JSX.Element {
  return (
    <div className="calc-sections">
      {sections.map((section) => (
        <div key={section.id} className="calc-card calc-section">
          {section.subSections.map((sub) => (
            <section key={sub.label} aria-label={sub.label}>
              <h3 className="stat-group-title">{sub.label}</h3>{" "}
              <span className="calc-extra">
                <TextSpans spans={sub.primaryExtra} /> | <TextSpans spans={sub.comparedExtra} />
              </span>
              <CompareCalcsTable
                rows={sub.rows}
                primaryLabel={primaryLabel}
                comparedLabel={comparedLabel}
              />
            </section>
          ))}
        </div>
      ))}
    </div>
  );
}

export { CompareCalcsSections };
