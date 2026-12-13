// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// The options of each set list are new on each render, as the sets of the builds change.

import { HeaderSelect } from "../../../header/HeaderSelect";
import type { JSX } from "react";
import type { NamedSetSummary } from "../../../backend/types";

/** The sets of one build and the selected one. */
interface SideSets {
  readonly sets: readonly NamedSetSummary[];
  readonly active: number;
  readonly onSelect: (id: number) => void;
}

interface SideSetSelectsProps {
  /** For example `Item set`. */
  readonly label: string;
  readonly primary: SideSets;
  readonly compared: SideSets;
}

function options(sets: readonly NamedSetSummary[]): { label: string; value: string }[] {
  return sets.map((set) => ({ label: set.title, value: String(set.id) }));
}

/** A set select for each build, as upstream's item set and tree set rows of the Items view. */
function SideSetSelects({ label, primary, compared }: SideSetSelectsProps): JSX.Element {
  return (
    <div className="compare-columns" role="group" aria-label={`${label}s`}>
      <HeaderSelect
        label={`${label}:`}
        ariaLabel={`Primary ${label.toLowerCase()}`}
        value={String(primary.active)}
        options={options(primary.sets)}
        onChange={(value) => {
          primary.onSelect(Number(value));
        }}
      />
      <HeaderSelect
        label={`${label}:`}
        ariaLabel={`Compared build ${label.toLowerCase()}`}
        value={String(compared.active)}
        options={options(compared.sets)}
        onChange={(value) => {
          compared.onSelect(Number(value));
        }}
      />
    </div>
  );
}

export { SideSetSelects };
