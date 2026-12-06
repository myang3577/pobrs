// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import { SECTIONS, sectionCount } from "./diff-text";
import type { BuildDiff } from "../../../backend/types";
import { DiffSection } from "./DiffSection";
import type { JSX } from "react";
import type { SectionName } from "./diff-text";
import { useState } from "react";

interface DiffTabsProps {
  readonly diff: BuildDiff;
  readonly name: string;
}

function levelText(diff: BuildDiff): string {
  if (diff.level_base === diff.level_target) {
    return `Level ${diff.level_base}`;
  }
  return `Level ${diff.level_base} → ${diff.level_target}`;
}

/** Stats, Tree, Items, Skills, and Config tabs, each with its count of differences. */
function DiffTabs({ diff, name }: DiffTabsProps): JSX.Element {
  const [section, setSection] = useState<SectionName>("Stats");
  return (
    <>
      <p className="muted">
        Changes from the current build to {name}. {levelText(diff)}.
      </p>
      <div role="tablist" aria-label="Diff sections" className="tabs compare-tabs">
        {SECTIONS.map((candidate) => (
          <button
            key={candidate}
            type="button"
            role="tab"
            aria-selected={section === candidate}
            onClick={() => {
              setSection(candidate);
            }}
          >
            {candidate} ({sectionCount(diff, candidate)})
          </button>
        ))}
      </div>
      <div role="tabpanel" aria-label={section} className="compare-panel">
        <DiffSection diff={diff} name={name} section={section} />
      </div>
    </>
  );
}

export { DiffTabs };
