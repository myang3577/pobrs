// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-object-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

// The set options are new on each render, as the sets of the build change.

// The IPC edit takes null for a choice to keep.
/* oxlint-disable unicorn/no-null */

import { CHARACTER_CHOICES, configValue, defaultText } from "../../config/catalog/options";
import { CompareConfigGrid } from "./CompareConfigGrid";
import { CompareConfigHeader } from "./CompareConfigHeader";
import type { CompareConfigRow } from "./config-rows";
import type { CompareViewProps } from "../compare-view-props";
import type { ComparedEdit } from "../../../backend/types";
import type { ConfigScalar } from "../../../backend/types/config";
import type { JSX } from "react";
import type { SetCharacterChoicesInput } from "../../../backend/types/character";
import { compareConfigSections } from "./config-rows";
import { useConfigCatalog } from "./use-config-catalog";

const NONE = 0;

/** Whether `value` is the default of the option, so that the input goes away. */
function isDefault(row: CompareConfigRow, value: ConfigScalar): boolean {
  return String(value) === defaultText(row.option);
}

/** The field of the compared edit for each character choice. */
const CHOICE_FIELDS = {
  bandit: "bandit",
  pantheonMajor: "pantheon_major",
  pantheonMinor: "pantheon_minor",
} as const;

/** The edit of the bandit or a pantheon god of a compared build. Other choices stay. */
function characterChoicesEdit(choice: keyof SetCharacterChoicesInput, value: string): ComparedEdit {
  return {
    bandit: null,
    kind: "character_choices",
    pantheon_major: null,
    pantheon_minor: null,
    [CHOICE_FIELDS[choice]]: value,
  };
}

/**
 * The config comparison of upstream: the config set and "Copy Config from Compare Build" above the
 * search and "Show All Configurations", then the section boxes in columns with the options of both
 * builds side by side, each editable. Ctrl+F focuses the search.
 */
function CompareConfig(props: CompareViewProps): JSX.Element {
  const { compared, index, onEditCompared, primary, viewState, workbench } = props;
  const { edits } = workbench;
  const catalog = useConfigCatalog(workbench, primary.game);
  const { query, setQuery, setShowAll, showAll } = viewState.config;
  const sections = compareConfigSections(catalog, { compared, primary }, { query, showAll });
  const primarySide = {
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
    name: "Compared build",
    onChange: async (row: CompareConfigRow, value: ConfigScalar): Promise<boolean> => {
      const { name } = row.option;
      const choice = CHARACTER_CHOICES.get(name);
      if (choice !== undefined) {
        return onEditCompared(characterChoicesEdit(choice, String(value)));
      }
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
      <CompareConfigHeader
        build={primary}
        index={index}
        edits={edits}
        query={query}
        showAll={showAll}
        onQuery={setQuery}
        onShowAll={setShowAll}
      />
      <p className="compare-config-heads">
        <span>{props.primaryLabel}</span>
        <span>{props.comparedLabel}</span>
      </p>
      <CompareConfigGrid
        sections={sections}
        build={primary}
        primary={primarySide}
        compared={comparedSide}
      />
      {sections.length === NONE && <p className="muted">No configuration options to display.</p>}
    </div>
  );
}

export { CompareConfig };
