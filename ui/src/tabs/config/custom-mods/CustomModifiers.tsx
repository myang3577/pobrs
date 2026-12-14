// Inline handlers are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, Game, IpcClient } from "../../../backend/types";
import type { BuildEdits } from "../../../state/edits/use-build-edits";
import { CustomModBlock } from "./CustomModBlock";
import type { JSX } from "react";
import { ModBrowserModal } from "../mod-browser/ModBrowserModal";
import type { TabDrafts } from "../../../state/use-tab-drafts";
import { useLiveCustomMods } from "./use-live-custom-mods";
import { useModLineSupport } from "./use-mod-line-support";
import { useState } from "react";

const DEFAULT_COLUMN = 1;

interface CustomModifiersProps {
  readonly build: BuildView;
  readonly game: Game;
  readonly loaded: boolean;
  readonly column: number | null;
  readonly open: boolean;
  readonly onToggle: () => void;
  /** Keeps in-flight edits when a tab switch unmounts the editor. */
  readonly draftSlot: TabDrafts["customMods"];
  /** Build generation and active config set. A draft of another scope is stale. */
  readonly draftScope: string;
  readonly onSave: BuildEdits["handleSaveCustomModBlocks"];
  readonly checkCustomModLines: IpcClient["checkCustomModLines"];
  readonly listModBrowserEntries: IpcClient["listModBrowserEntries"];
  readonly previewCustomModBlock: IpcClient["previewCustomModBlock"];
}

/**
 * Collapsible `Custom Modifiers` section of the Configuration tab matching upstream PoB:
 * `"Add Mod Group"` at top, live-applied blocks with `[X] [Title] [Add Mod] [Checkbox]`, per-line
 * parse highlighting, enable-checkbox stat diff tooltips, and the `Mod Browser` popup.
 */
function CustomModifiers({
  build,
  game,
  loaded,
  column,
  open,
  onToggle,
  draftSlot,
  draftScope,
  onSave,
  checkCustomModLines,
  listModBrowserEntries,
  previewCustomModBlock,
}: CustomModifiersProps): JSX.Element {
  const mods = useLiveCustomMods({
    onSave,
    saved: build.custom_mod_blocks,
    scope: draftScope,
    slot: draftSlot,
  });
  const lineSupported = useModLineSupport(game, mods.blocks, checkCustomModLines);
  const [browserIndex, setBrowserIndex] = useState<number>();

  return (
    <details
      className="config-group config-section custom-mods"
      data-column={column ?? DEFAULT_COLUMN}
      open={open}
    >
      <summary
        onClick={(event) => {
          event.preventDefault();
          onToggle();
        }}
      >
        Custom Modifiers
      </summary>
      <button type="button" className="custom-mod-add-group" onClick={mods.handleAddGroup}>
        Add Mod Group
      </button>
      {mods.blocks.map((block, index) => (
        <CustomModBlock
          key={block.key}
          block={block}
          index={index}
          build={build}
          previewCustomModBlock={previewCustomModBlock}
          lineSupported={lineSupported}
          onUpdate={(patch) => {
            mods.handleUpdateGroup(index, patch);
          }}
          onDelete={() => {
            mods.handleRemoveGroup(index);
          }}
          onOpenBrowser={() => {
            setBrowserIndex(index);
          }}
        />
      ))}
      {browserIndex !== undefined && (
        <ModBrowserModal
          game={game}
          loaded={loaded}
          listModBrowserEntries={listModBrowserEntries}
          onAdd={(modText) => {
            mods.handleAppendMod(browserIndex, modText);
          }}
          onClose={() => {
            setBrowserIndex(undefined);
          }}
        />
      )}
    </details>
  );
}

export { CustomModifiers };
