// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// The row and its cell are small local components of the section.
/* oxlint-disable react/no-multi-comp */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { CompareConfigRow, CompareConfigSection as Section } from "./config-rows";
import type { BuildView } from "../../../backend/types";
import type { ConfigScalar } from "../../../backend/types/config";
import type { JSX } from "react";
import { OptionControl } from "../../config/catalog/OptionControl";
import { tooltipLines } from "../../config/catalog/row/option-tooltip";
import { useMemo } from "react";
import { useRowHover } from "../../config/catalog/row/use-row-hover";

/** The edits of the options of one build. */
interface SideEdits {
  /** Accessible name of the control of the side, for example `Compared build`. */
  readonly name: string;
  readonly onChange: (row: CompareConfigRow, value: ConfigScalar) => Promise<boolean>;
  readonly onClear: (row: CompareConfigRow) => Promise<boolean>;
}

interface CompareConfigSectionProps {
  readonly section: Section;
  /** The active build, whose values fill the tooltips of the options. */
  readonly build: BuildView;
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

/**
 * One option with the control of each build. A hover shows the tooltip of the option of upstream
 * `ConfigTab`, as upstream reuses it for both controls.
 */
function Row({
  row,
  build,
  primary,
  compared,
}: Omit<CompareConfigSectionProps, "section"> & { readonly row: CompareConfigRow }): JSX.Element {
  const { hovered, handleHover, handleHoverEnd } = useRowHover();
  const choice = row.option.choices.find(({ value }) => String(value) === row.primary.shown);
  const lines = tooltipLines({ invalid: false, option: row.option }, build, choice);
  return (
    <div
      className="compare-config-option"
      onMouseEnter={handleHover}
      onMouseLeave={handleHoverEnd}
      onFocus={handleHover}
      onBlur={handleHoverEnd}
    >
      <div
        role="group"
        aria-label={row.option.label}
        className="compare-config-row"
        data-differs={row.differs}
      >
        <span>{row.option.label}</span>
        <Cell row={row} side={primary} value={row.primary} />
        <Cell row={row} side={compared} value={row.compared} />
      </div>
      {hovered && lines.length > NONE && (
        <div className="config-option-tooltip" role="tooltip">
          {lines.map(({ text, tone }) => (
            <div key={text} data-tone={tone}>
              {text}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

/** A section box of upstream's config comparison, with its count of differences. */
function CompareConfigSection({
  section,
  build,
  primary,
  compared,
}: CompareConfigSectionProps): JSX.Element {
  const diffs = section.rows.filter(({ differs }) => differs).length;
  let title = section.name;
  if (diffs > NONE) {
    title = `${section.name}  (${diffs} diff)`;
  }
  return (
    <section
      aria-label={section.name}
      className="config-group config-section compare-config-section"
      data-column={section.column ?? undefined}
    >
      <h4 className="compare-config-section-title">{title}</h4>
      {section.rows.map((row) => (
        <Row key={row.option.id} row={row} build={build} primary={primary} compared={compared} />
      ))}
    </section>
  );
}

export { CompareConfigSection };
export type { SideEdits };
