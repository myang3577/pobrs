// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, IpcClient } from "../../../backend/types";
import type { CatalogRow, CatalogSection } from "./visible-sections";
import type { ConfigChoice, ConfigScalar } from "../../../backend/types/config";
import { ConfigOptionRow } from "./row/ConfigOptionRow";
import type { JSX } from "react";
import type { OptionRow } from "./options";
import { isHeading } from "./visible-sections";

interface ConfigSectionPanelProps {
  readonly section: CatalogSection;
  readonly build: BuildView;
  readonly preview: IpcClient["previewConfigCheck"];
  readonly bossPreset: ConfigChoice | undefined;
  /** Whether the section shows its rows. */
  readonly open: boolean;
  readonly onToggle: () => void;
  readonly onChange: (row: OptionRow, value: ConfigScalar) => Promise<boolean>;
  readonly onClear: (row: OptionRow) => Promise<boolean>;
}

/** A section of the Configuration tab with its headings and options, which can collapse. */
function ConfigSectionPanel(props: ConfigSectionPanelProps): JSX.Element {
  const { section, open, onToggle } = props;

  function renderRow(row: CatalogRow): JSX.Element {
    if (isHeading(row)) {
      return (
        <h4 className="config-heading" key={row.id}>
          {row.label}
        </h4>
      );
    }
    return (
      <ConfigOptionRow
        key={row.option.id}
        row={row}
        build={props.build}
        preview={props.preview}
        bossPreset={props.bossPreset}
        onChange={props.onChange}
        onClear={props.onClear}
      />
    );
  }

  return (
    <details
      className="config-group config-section"
      data-column={section.column ?? undefined}
      open={open}
    >
      <summary
        onClick={(event) => {
          event.preventDefault();
          onToggle();
        }}
      >
        {section.name}
      </summary>
      {section.rows.map((row) => renderRow(row))}
    </details>
  );
}

export { ConfigSectionPanel };
