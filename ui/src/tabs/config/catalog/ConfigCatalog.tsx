// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { BuildView, IpcClient } from "../../../backend/types";
import { CHARACTER_CHOICES, configValue, defaultText, selectedBossPreset } from "./options";
import type { ConfigScalar, ConfigSection } from "../../../backend/types/config";
import type { BuildEdits } from "../../../state/edits/use-build-edits";
import { ConfigSearchBox } from "./ConfigSearchBox";
import { ConfigSectionPanel } from "./ConfigSectionPanel";
import { CustomModifiers } from "../CustomModifiers";
import type { JSX } from "react";
import type { OptionRow } from "./options";
import type { TabDrafts } from "../../../state/use-tab-drafts";
import { customModsScope } from "../../../state/use-tab-drafts";
import { useConfigCatalog } from "./use-config-catalog";
import { useRef } from "react";

interface ConfigCatalogProps {
  readonly build: BuildView;
  readonly sections: readonly ConfigSection[];
  readonly edits: BuildEdits;
  readonly buildGeneration: number;
  readonly drafts: TabDrafts;
  readonly preview: IpcClient["previewConfigValue"];
}

/**
 * The config options of upstream in their sections, with a search and the Show All toggle, and the
 * custom modifiers.
 */
function ConfigCatalog({
  build,
  sections,
  edits,
  buildGeneration,
  drafts,
  preview,
}: ConfigCatalogProps): JSX.Element {
  const grid = useRef<HTMLDivElement>(null);
  const catalog = useConfigCatalog(sections, build, grid);
  const scope = customModsScope(buildGeneration, build);
  const bossPreset = selectedBossPreset(sections, build);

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
        query={catalog.query}
        showAll={catalog.showAll}
        onChange={catalog.handleSearch}
        onToggle={catalog.handleToggleShowAll}
      />
      <div ref={grid} className="config-sections">
        {catalog.visible.map((section) => (
          <ConfigSectionPanel
            key={section.name}
            section={section}
            build={build}
            preview={preview}
            bossPreset={bossPreset}
            open={catalog.isOpen(section.name)}
            onToggle={() => {
              catalog.toggleSection(section.name);
            }}
            onChange={handleChange}
            onClear={handleClear}
          />
        ))}
      </div>
      <CustomModifiers
        key={scope}
        saved={build.custom_mod_blocks}
        draftSlot={drafts.customMods}
        draftScope={scope}
        onApply={edits.handleSetCustomModBlocks}
      />
    </>
  );
}

export { ConfigCatalog };
