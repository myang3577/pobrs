// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop, react-perf/jsx-no-new-object-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// The set options are new on each render, as the sets of the build change.
/* oxlint-disable react-perf/jsx-no-new-array-as-prop */

import { CHARACTER_CHOICES, configValue, defaultText } from "../../config/catalog/options";
import type { CompareConfigRow } from "./config-rows";
import { CompareConfigSection } from "./CompareConfigSection";
import type { CompareViewProps } from "../compare-view-props";
import type { ConfigScalar } from "../../../backend/types/config";
import { HeaderSelect } from "../../../header/HeaderSelect";
import type { JSX } from "react";
import { compareConfigSections } from "./config-rows";
import { useConfigCatalog } from "./use-config-catalog";
import { useState } from "react";

const MORE_THAN_ONE = 1;
const NONE = 0;

/** The label of upstream's toggle button. */
function toggleLabel(showAll: boolean): string {
  if (showAll) {
    return "Hide Ineligible Configurations";
  }
  return "Show All Configurations";
}

/** Whether `value` is the default of the option, so that the input goes away. */
function isDefault(row: CompareConfigRow, value: ConfigScalar): boolean {
  return String(value) === defaultText(row.option);
}

/** The config comparison of upstream: both builds' options side by side, each editable. */
function CompareConfig(props: CompareViewProps): JSX.Element {
  const { compared, index, onEditCompared, primary, workbench } = props;
  const { edits } = workbench;
  const catalog = useConfigCatalog(workbench, primary.game);
  const [query, setQuery] = useState("");
  const [showAll, setShowAll] = useState(false);
  const sections = compareConfigSections(catalog, { compared, primary }, { query, showAll });
  const primarySide = {
    canEdit: (): boolean => true,
    name: "Your build",
    onChange: async (row: CompareConfigRow, value: ConfigScalar): Promise<boolean> => {
      const choice = CHARACTER_CHOICES.get(row.option.name);
      if (choice !== undefined) {
        return edits.handleSetCharacterChoices({ [choice]: String(value) });
      }
      if (isDefault(row, value)) {
        return row.primary.saved === undefined || edits.handleRemoveConfig(row.option.name);
      }
      return edits.handleSetConfig(row.option.name, configValue(value));
    },
    onClear: async (row: CompareConfigRow): Promise<boolean> =>
      row.primary.saved === undefined || edits.handleRemoveConfig(row.option.name),
  };
  const comparedSide = {
    // The compared build keeps its bandit and pantheon outside the config set.
    canEdit: (row: CompareConfigRow): boolean => !CHARACTER_CHOICES.has(row.option.name),
    name: "Compared build",
    onChange: async (row: CompareConfigRow, value: ConfigScalar): Promise<boolean> => {
      const { name } = row.option;
      if (isDefault(row, value)) {
        return onEditCompared({ kind: "remove_config", name });
      }
      return onEditCompared({ kind: "config", name, value: configValue(value) });
    },
    onClear: async (row: CompareConfigRow): Promise<boolean> =>
      onEditCompared({ kind: "remove_config", name: row.option.name }),
  };
  return (
    <div className="compare-config">
      <div className="compare-bar">
        <HeaderSelect
          label="Config set:"
          ariaLabel="Your config set"
          disabled={primary.config_sets.length <= MORE_THAN_ONE}
          value={String(primary.active_config_set)}
          options={primary.config_sets.map((set) => ({ label: set.title, value: String(set.id) }))}
          onChange={(value) => {
            void edits.handleSetActiveConfigSet(Number(value));
          }}
        />
        <button
          type="button"
          onClick={() => {
            void edits.handleCopyComparedConfig(index);
          }}
        >
          Copy Config from Compare Build
        </button>
        <button
          type="button"
          onClick={() => {
            setShowAll(!showAll);
          }}
        >
          {toggleLabel(showAll)}
        </button>
        <input
          type="search"
          aria-label="Search config options"
          placeholder="Search"
          value={query}
          onChange={(event) => {
            setQuery(event.target.value);
          }}
        />
      </div>
      <p className="compare-config-heads">
        <span>{props.primaryLabel}</span>
        <span>{props.comparedLabel}</span>
      </p>
      {sections.map((section) => (
        <CompareConfigSection
          key={section.name}
          section={section}
          primary={primarySide}
          compared={comparedSide}
        />
      ))}
      {sections.length === NONE && <p className="muted">No configuration options to display.</p>}
    </div>
  );
}

export { CompareConfig };
