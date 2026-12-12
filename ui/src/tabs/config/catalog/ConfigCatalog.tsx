// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// The section is a small local component of the catalog.
/* oxlint-disable react/no-multi-comp */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { CHARACTER_CHOICES, configValue, defaultText, groupRows, visibleSections } from "./options";
import type { ConfigScalar, ConfigSection } from "../../../backend/types/config";
import { Fragment, useState } from "react";
import type { OptionRow, RowGroup, VisibleSection } from "./options";
import type { BuildEdits } from "../../../state/edits/use-build-edits";
import type { BuildView } from "../../../backend/types";
import { ConfigSearchBox } from "./ConfigSearchBox";
import { CustomModifiers } from "../CustomModifiers";
import type { JSX } from "react";
import { OptionControl } from "./OptionControl";
import type { TabDrafts } from "../../../state/use-tab-drafts";
import { customModsScope } from "../../../state/use-tab-drafts";

const CUSTOM_MODIFIERS = "Custom modifiers";
const NONE = 0;

/** Life percentages of the tooltips when the build has no such stat. */
const FULL_PERCENT = 100;
const LOW_LIFE_PERCENT = 50;

interface ConfigCatalogProps {
  readonly build: BuildView;
  readonly sections: readonly ConfigSection[];
  readonly edits: BuildEdits;
  readonly buildGeneration: number;
  readonly drafts: TabDrafts;
}

interface SectionProps {
  readonly section: VisibleSection;
  readonly build: BuildView;
  readonly onChange: (row: OptionRow, value: ConfigScalar) => Promise<boolean>;
  readonly onClear: (row: OptionRow) => Promise<boolean>;
}

/** The tooltip with the life thresholds of the build. */
function tooltipText(tooltip: string | null, build: BuildView): string | undefined {
  const fullLife = build.stats["FullLifePercentage"] ?? FULL_PERCENT;
  const lowLife = build.stats["LowLifePercentage"] ?? LOW_LIFE_PERCENT;
  return tooltip
    ?.replace("{full_life}", String(fullLife))
    .replace("{low_life_reserved}", String(FULL_PERCENT - lowLife));
}

function Section({ section, build, onChange, onClear }: SectionProps): JSX.Element {
  function rowsOf(group: RowGroup): readonly JSX.Element[] {
    return group.rows.map((row) => (
      <div
        key={row.option.id}
        className="config-option"
        title={tooltipText(row.option.tooltip, build)}
      >
        <OptionControl
          option={row.option}
          value={row.value}
          onChange={async (value) => onChange(row, value)}
          onClear={async () => onClear(row)}
        />
        {row.value.changed && <span className="badge">Changed</span>}
      </div>
    ));
  }
  function groupOf(group: RowGroup): JSX.Element {
    if (group.heading === null) {
      return <Fragment key={group.id}>{rowsOf(group)}</Fragment>;
    }
    return (
      <div key={group.id} className="config-heading" role="group" aria-label={group.heading}>
        <h4>{group.heading}</h4>
        {rowsOf(group)}
      </div>
    );
  }
  return (
    <details className="config-group config-section" open>
      <summary>{section.name}</summary>
      {groupRows(section.rows).map((group) => groupOf(group))}
    </details>
  );
}

/** The config options of upstream in their sections, with a search, and the custom modifiers. */
function ConfigCatalog({
  build,
  sections,
  edits,
  buildGeneration,
  drafts,
}: ConfigCatalogProps): JSX.Element {
  const [query, setQuery] = useState("");
  const [showAll, setShowAll] = useState(false);
  const visible = visibleSections(sections, build, { query, showAll });
  const customMods = CUSTOM_MODIFIERS.toLowerCase().includes(query.trim().toLowerCase());
  const scope = customModsScope(buildGeneration, build);

  async function handleClear({ option, value }: OptionRow): Promise<boolean> {
    return value.saved === undefined || edits.handleRemoveConfig(option.name);
  }

  async function handleChange(row: OptionRow, value: ConfigScalar): Promise<boolean> {
    const { option } = row;
    const choice = CHARACTER_CHOICES.get(option.name);
    if (choice !== undefined) {
      return edits.handleSetCharacterChoices({ [choice]: String(value) });
    }
    if (String(value) === defaultText(option)) {
      return handleClear(row);
    }
    return edits.handleSetConfig(option.name, configValue(value));
  }

  return (
    <>
      <ConfigSearchBox
        query={query}
        anyMatch={customMods || visible.length > NONE}
        onChange={setQuery}
      />
      <label className="check">
        <input
          type="checkbox"
          checked={showAll}
          onChange={(event) => {
            setShowAll(event.target.checked);
          }}
        />
        Show all options
      </label>
      <div className="config-sections">
        {visible.map((section) => (
          <Section
            key={section.name}
            section={section}
            build={build}
            onChange={handleChange}
            onClear={handleClear}
          />
        ))}
      </div>
      {customMods && (
        <CustomModifiers
          key={scope}
          saved={build.custom_mod_blocks}
          draftSlot={drafts.customMods}
          draftScope={scope}
          onApply={edits.handleSetCustomModBlocks}
        />
      )}
    </>
  );
}

export { ConfigCatalog };
