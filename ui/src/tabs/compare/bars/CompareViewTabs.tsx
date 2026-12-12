// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { CompareViewName } from "../compare-views";
import type { JSX } from "react";
import { VIEW_ORDER } from "../compare-views";

interface CompareViewTabsProps {
  readonly view: CompareViewName;
  readonly onChange: (view: CompareViewName) => void;
}

/** The Summary, Tree, Skills, Items, Calcs, and Config buttons of upstream. */
function CompareViewTabs({ view, onChange }: CompareViewTabsProps): JSX.Element {
  return (
    <div role="tablist" aria-label="Compare views" className="tabs compare-tabs">
      {VIEW_ORDER.map((name) => (
        <button
          key={name}
          type="button"
          role="tab"
          aria-selected={view === name}
          onClick={() => {
            onChange(name);
          }}
        >
          {name}
        </button>
      ))}
    </div>
  );
}

export { CompareViewTabs };
