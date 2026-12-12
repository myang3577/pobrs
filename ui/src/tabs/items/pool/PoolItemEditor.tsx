// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { BuildItemView, Game, RuneOption } from "../../../backend/types";
import { guardControlHandlers, useExclusiveEdit } from "../editor-tools/item-edit-lock";
import { CardLayout } from "../card/CardLayout";
import { ItemControls } from "../ItemControls";
import type { ItemEditContext } from "../ItemControls";
import type { JSX } from "react";
import { RawItemEditForm } from "../editor-tools/RawItemEditForm";
import { anointRankingFor } from "../editor-tools/crafting/anoint/anoint-rank-settings";
import { useState } from "react";

const NO_RUNES: readonly RuneOption[] = [];

/** A structured edit refreshes the item text, which would discard unsaved raw text edits. */
const DIRTY_DRAFT_REASON = "Save or discard raw text edits before using structured controls";

function lockedReasonOf(unchanged: boolean): string | undefined {
  if (unchanged) {
    return undefined;
  }
  return DIRTY_DRAFT_REASON;
}

interface PoolItemEditorProps extends ItemEditContext {
  readonly game: Game;
  readonly item: BuildItemView;
  readonly onSave: (itemId: number, rawText: string) => Promise<boolean>;
  readonly onClose: () => void;
}

function useSyncedRawDraft(raw: string): readonly [string, (next: string) => void] {
  const [state, setState] = useState({ baseRaw: raw, draft: raw });
  let { draft } = state;
  if (state.baseRaw !== raw) {
    draft = raw;
    setState({ baseRaw: raw, draft: raw });
  }
  return [
    draft,
    (next) => {
      setState({ baseRaw: raw, draft: next });
    },
  ];
}

/** The ID of the item while its text is not edited. */
function savedItemId(id: number, unchanged: boolean): number | undefined {
  if (unchanged) {
    return id;
  }
  return undefined;
}

/** Inline editor for a build item or tree jewel by ID, with crafting and variant controls. */
function PoolItemEditor({
  buildRevision,
  game,
  loaded = false,
  item,
  tree,
  listBaseItems,
  availableItemAffixes,
  rankAnoints,
  anointRankSettings,
  runesCatalog = NO_RUNES,
  controlHandlers,
  craftOpen,
  onCraftOpenChange,
  affixOpen,
  onAffixOpenChange,
  onSave,
  onClose,
}: PoolItemEditorProps): JSX.Element {
  const [draft, setDraft] = useSyncedRawDraft(item.raw);
  /** Runs one edit at a time. The raw text and the structured controls wait while it runs. */
  const { runExclusive, saving } = useExclusiveEdit();
  const unchanged = draft.trim() === item.raw.trim();

  async function save(text: string): Promise<void> {
    if (await runExclusive(async () => onSave(item.id, text))) {
      onClose();
    }
  }

  // A structured edit refreshes the item text, which would discard raw text typed meanwhile.
  async function runStructured(edit: () => Promise<boolean>): Promise<boolean> {
    if (!unchanged) {
      return false;
    }
    return runExclusive(edit);
  }

  return (
    <CardLayout
      raw={draft}
      base={item.craft_state}
      itemId={savedItemId(item.id, unchanged)}
      toggleable
    >
      <div className="item-editor">
        {controlHandlers !== undefined && (
          <ItemControls
            game={game}
            buildRevision={buildRevision}
            loaded={loaded}
            itemId={item.id}
            controls={item.controls}
            craftState={item.craft_state}
            tree={tree}
            listBaseItems={listBaseItems}
            availableItemAffixes={availableItemAffixes}
            anointRanking={anointRankingFor(item.equipped_slot, rankAnoints, anointRankSettings)}
            runesCatalog={runesCatalog}
            disabled={saving}
            lockedReason={lockedReasonOf(unchanged)}
            craftOpen={craftOpen}
            onCraftOpenChange={onCraftOpenChange}
            affixOpen={affixOpen}
            onAffixOpenChange={onAffixOpenChange}
            handlers={guardControlHandlers(controlHandlers, runStructured)}
          />
        )}
        <RawItemEditForm
          formLabel="Edit pool item"
          textareaLabel="Edit pool item text"
          saveLabel="Save pool item"
          draft={draft}
          unchanged={unchanged}
          saving={saving}
          onDraftChange={setDraft}
          onSubmit={() => {
            void save(draft);
          }}
          onCancel={onClose}
        />
      </div>
    </CardLayout>
  );
}

export { PoolItemEditor };
