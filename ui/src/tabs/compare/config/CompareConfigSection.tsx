// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// The row is a small local component of the section.
/* oxlint-disable react/no-multi-comp */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { CompareConfigRow, CompareConfigSection as Section } from "./config-rows";
import type { ConfigScalar } from "../../../backend/types/config";
import type { JSX } from "react";
import { OptionControl } from "../../config/catalog/OptionControl";
import { useMemo } from "react";

/** The edits of the options of one build. `undefined` when the option is not editable there. */
interface SideEdits {
  /** Accessible name of the control of the side, for example `Compared build`. */
  readonly name: string;
  readonly onChange: (row: CompareConfigRow, value: ConfigScalar) => Promise<boolean>;
  readonly onClear: (row: CompareConfigRow) => Promise<boolean>;
  /** Whether the side can change the option. */
  readonly canEdit: (row: CompareConfigRow) => boolean;
}

interface CompareConfigSectionProps {
  readonly section: Section;
  readonly primary: SideEdits;
  readonly compared: SideEdits;
}

const NONE = 0;

function Cell({
  row,
  side,
  value,
}: {
  readonly row: CompareConfigRow;
  readonly side: SideEdits;
  readonly value: CompareConfigRow["primary"];
}): JSX.Element {
  const option = useMemo(() => ({ ...row.option, label: side.name }), [row.option, side.name]);
  if (!side.canEdit(row)) {
    return <span aria-label={side.name}>{value.shown}</span>;
  }
  return (
    <OptionControl
      option={option}
      value={value}
      hideLabel
      onChange={async (next) => side.onChange(row, next)}
      onClear={async () => side.onClear(row)}
    />
  );
}

/** A section of upstream's config comparison, with its count of differences. */
function CompareConfigSection({
  section,
  primary,
  compared,
}: CompareConfigSectionProps): JSX.Element {
  const diffs = section.rows.filter(({ differs }) => differs).length;
  let title = section.name;
  if (diffs > NONE) {
    title = `${section.name}  (${diffs} diff)`;
  }
  return (
    <details className="config-group config-section" open>
      <summary>{title}</summary>
      {section.rows.map((row) => (
        <div
          key={row.option.id}
          role="group"
          aria-label={row.option.label}
          className="compare-config-row"
          data-differs={row.differs}
        >
          <span>{row.option.label}</span>
          <Cell row={row} side={primary} value={row.primary} />
          <Cell row={row} side={compared} value={row.compared} />
        </div>
      ))}
    </details>
  );
}

export { CompareConfigSection };
