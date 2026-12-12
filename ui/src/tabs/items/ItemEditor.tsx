// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { Game, ItemControlsMeta, ItemView, RuneOption } from "../../backend/types";
import { guardControlHandlers, useExclusiveEdit } from "./editor-tools/item-edit-lock";
import { CardLayout } from "./card/CardLayout";
import { CopyButton } from "../../header/CopyButton";
import { ItemControls } from "./ItemControls";
import type { ItemEditContext } from "./ItemControls";
import type { JSX } from "react";
import type { PreviewEquipFn } from "./pool/use-item-diff-preview";
import { RawItemEditForm } from "./editor-tools/RawItemEditForm";
import { anointRankingFor } from "./editor-tools/crafting/anoint/anoint-rank-settings";
import { useItemDiffSections } from "./pool/use-item-diff-preview";
import { useSelectedItemCopyTarget } from "./card/clipboard/item-clipboard";
import { useState } from "react";

interface ItemEditorProps extends ItemEditContext {
  readonly buildRevision: number;
  readonly game: Game;
  readonly item: ItemView;
  readonly controls?: ItemControlsMeta | undefined;
  readonly onSave: (slot: string, rawText: string) => Promise<boolean>;
  readonly onPreview: PreviewEquipFn | undefined;
}

const NO_RUNES: readonly RuneOption[] = [];

function previewTextOf(draft: string | undefined, unchanged: boolean): string | undefined {
  if (draft === undefined || unchanged) {
    return undefined;
  }
  return draft;
}

function useOptionalRawDraft(
  raw: string,
): readonly [string | undefined, (next: string | undefined) => void] {
  const [state, setState] = useState<{
    readonly baseRaw: string;
    readonly draft: string | undefined;
  }>({ baseRaw: raw, draft: undefined });
  let { draft } = state;
  if (state.baseRaw !== raw) {
    draft = undefined;
    setState({ baseRaw: raw, draft: undefined });
  }
  return [
    draft,
    (next) => {
      setState({ baseRaw: raw, draft: next });
    },
  ];
}

/** Raw item text and structured controls of an equipped slot, with live stat-diff badges. */
function ItemEditor({
  buildRevision,
  game,
  loaded = false,
  item,
  controls,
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
  onPreview,
}: ItemEditorProps): JSX.Element {
  const [draft, setDraft] = useOptionalRawDraft(item.raw);
  const { runExclusive, saving } = useExclusiveEdit();
  useSelectedItemCopyTarget(item.raw);
  const unchanged = draft !== undefined && draft.trim() === item.raw.trim();
  const diffs = useItemDiffSections(onPreview, {
    rawText: previewTextOf(draft, unchanged),
    revision: buildRevision,
    slots: [item.slot],
  });

  if (draft === undefined) {
    return (
      <CardLayout raw={item.raw} base={item.craft_state} itemId={item.id} toggleable>
        <div className="item-editor">
          {controls !== undefined && controlHandlers !== undefined && (
            <ItemControls
              game={game}
              buildRevision={buildRevision}
              loaded={loaded}
              itemId={item.id}
              controls={controls}
              craftState={item.craft_state}
              tree={tree}
              listBaseItems={listBaseItems}
              availableItemAffixes={availableItemAffixes}
              anointRanking={anointRankingFor(item.slot, rankAnoints, anointRankSettings)}
              runesCatalog={runesCatalog}
              disabled={saving}
              craftOpen={craftOpen}
              onCraftOpenChange={onCraftOpenChange}
              affixOpen={affixOpen}
              onAffixOpenChange={onAffixOpenChange}
              handlers={guardControlHandlers(controlHandlers, runExclusive)}
            />
          )}
          <pre aria-label="Item text">{item.raw}</pre>
          <div className="form-row">
            <button
              type="button"
              disabled={saving}
              onClick={() => {
                setDraft(item.raw);
              }}
            >
              Edit item text
            </button>
            <CopyButton label={`${item.slot} item text`} text={item.raw} />
          </div>
        </div>
      </CardLayout>
    );
  }
  async function save(text: string): Promise<void> {
    if (await runExclusive(async () => onSave(item.slot, text))) {
      setDraft(undefined);
    }
  }
  return (
    <CardLayout raw={draft} base={item.craft_state} diffs={diffs}>
      <RawItemEditForm
        formLabel="Edit item"
        textareaLabel="Edit item text"
        saveLabel="Save item"
        draft={draft}
        unchanged={unchanged}
        saving={saving}
        onDraftChange={setDraft}
        onSubmit={() => {
          void save(draft);
        }}
        onCancel={() => {
          setDraft(undefined);
        }}
      />
    </CardLayout>
  );
}

export { ItemEditor };
