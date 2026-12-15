// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { BuildView, Game, IpcClient } from "../../../backend/types";
import { CHARACTER_CHOICES, configValue, defaultText, selectedBossPreset } from "./options";
import { CUSTOM_MODIFIERS_SECTION, useConfigCatalog } from "./use-config-catalog";
import type { ConfigScalar, ConfigSection } from "../../../backend/types/config";
import type { BuildEdits } from "../../../state/edits/use-build-edits";
import { ConfigSearchBox } from "./ConfigSearchBox";
import { ConfigSectionPanel } from "./ConfigSectionPanel";
import { CustomModifiers } from "../custom-mods/CustomModifiers";
import type { JSX } from "react";
import type { OptionRow } from "./options";
import type { TabDrafts } from "../../../state/use-tab-drafts";
import { customModsScope } from "../../../state/use-tab-drafts";
import { useRef } from "react";

const DEFAULT_CUSTOM_COLUMN = 1;

interface ConfigCatalogProps {
  readonly build: BuildView;
  readonly game: Game;
  readonly loaded: boolean;
  readonly sections: readonly ConfigSection[];
  readonly edits: BuildEdits;
  readonly buildGeneration: number;
  readonly drafts: TabDrafts;
  readonly preview: IpcClient["previewConfigValue"];
  readonly previewCustomModBlock: IpcClient["previewCustomModBlock"];
  readonly checkCustomModLines: IpcClient["checkCustomModLines"];
  readonly listModBrowserEntries: IpcClient["listModBrowserEntries"];
}

/**
 * The config options of upstream in their sections, with a search and the Show All toggle, and the
 * custom modifiers section at its upstream position.
 */
function ConfigCatalog({
  build,
  game,
  loaded,
  sections,
  edits,
  buildGeneration,
  drafts,
  preview,
  previewCustomModBlock,
  checkCustomModLines,
  listModBrowserEntries,
}: ConfigCatalogProps): JSX.Element {
  const grid = useRef<HTMLDivElement>(null);
  const catalog = useConfigCatalog(sections, build, grid);
  const scope = customModsScope(buildGeneration, build);
  const bossPreset = selectedBossPreset(sections, build);
  const hasCustomSection = catalog.visible.some(
    (section) => section.name === CUSTOM_MODIFIERS_SECTION,
  );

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

  function renderCustomModifiers(column: number | null): JSX.Element {
    return (
      <CustomModifiers
        key={`${CUSTOM_MODIFIERS_SECTION}:${scope}`}
        build={build}
        game={game}
        loaded={loaded}
        column={column}
        open={catalog.isOpen(CUSTOM_MODIFIERS_SECTION)}
        onToggle={() => {
          catalog.toggleSection(CUSTOM_MODIFIERS_SECTION);
        }}
        draftSlot={drafts.customMods}
        draftScope={scope}
        onSave={edits.handleSaveCustomModBlocks}
        checkCustomModLines={checkCustomModLines}
        listModBrowserEntries={listModBrowserEntries}
        previewCustomModBlock={previewCustomModBlock}
      />
    );
  }

  function renderSection(section: (typeof catalog.visible)[number]): JSX.Element {
    if (section.name === CUSTOM_MODIFIERS_SECTION) {
      return renderCustomModifiers(section.column);
    }
    return (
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
    );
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
        {catalog.visible.map((section) => renderSection(section))}
        {!hasCustomSection && renderCustomModifiers(DEFAULT_CUSTOM_COLUMN)}
      </div>
    </>
  );
}

export { ConfigCatalog };
