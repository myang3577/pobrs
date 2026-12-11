// Props carry readonly control metadata, craft state, and rune catalogs.

import type {
  AffixQuery,
  AnointRankResult,
  ApplyAffixRequest,
  BaseItemOption,
  Game,
  ItemAffixPool,
  ItemControlsMeta,
  ItemCraftPatch,
  ItemCraftState,
  RankAnointsInput,
  RuneOption,
  TreeGraphView,
  VariantSlot,
} from "../../backend/types";
import type {
  AnointRankSettingsState,
  AnointRanking,
} from "./editor-tools/crafting/anoint/anoint-rank-settings";
import { ItemCraftWorkbench } from "./editor-tools/crafting/ItemCraftWorkbench";
import type { JSX } from "react";
import { ModRangeControls } from "./editor-tools/ModRangeControls";
import { RuneSocketControls } from "./editor-tools/RuneSocketControls";
import { VariantControl } from "./editor-tools/VariantControl";

interface ItemControlHandlers {
  readonly handleSetItemRune: (
    itemId: number,
    socketIndex: number,
    runeName: string | null,
  ) => Promise<boolean>;
  readonly handleSetItemVariant: (itemId: number, variant: number) => Promise<boolean>;
  readonly handleSetItemVariantSlot?:
    | ((itemId: number, slot: VariantSlot, variantId: number) => Promise<boolean>)
    | undefined;
  readonly handleSetItemModRange: (
    itemId: number,
    lineId: number,
    value: number,
  ) => Promise<boolean>;
  readonly handleUpdateItemCraft?:
    | ((itemId: number, patch: ItemCraftPatch) => Promise<boolean>)
    | undefined;
  readonly handleApplyItemAffix?:
    | ((itemId: number, request: ApplyAffixRequest) => Promise<boolean>)
    | undefined;
}

/** Shared crafting catalog and control props forwarded to equipped and pool item editors. */
interface ItemEditContext {
  readonly buildRevision?: number | undefined;
  readonly loaded?: boolean | undefined;
  readonly tree?: TreeGraphView | undefined;
  readonly listBaseItems?: ((game: Game) => Promise<readonly BaseItemOption[]>) | undefined;
  readonly availableItemAffixes?:
    | ((itemId: number, query?: AffixQuery) => Promise<ItemAffixPool>)
    | undefined;
  readonly rankAnoints?: ((input: RankAnointsInput) => Promise<AnointRankResult>) | undefined;
  /**
   * Anoint ranking settings, owned above the editors because applying an anoint changes the item
   * text and remounts them.
   */
  readonly anointRankSettings?: AnointRankSettingsState | undefined;
  readonly runesCatalog?: readonly RuneOption[] | undefined;
  readonly controlHandlers?: ItemControlHandlers | undefined;
  readonly craftOpen?: boolean | undefined;
  readonly onCraftOpenChange?: ((open: boolean) => void) | undefined;
  readonly affixOpen?: boolean | undefined;
  readonly onAffixOpenChange?: ((open: boolean) => void) | undefined;
}

type SharedControlProps = Pick<
  ItemEditContext,
  | "affixOpen"
  | "availableItemAffixes"
  | "buildRevision"
  | "craftOpen"
  | "listBaseItems"
  | "loaded"
  | "onAffixOpenChange"
  | "onCraftOpenChange"
  | "tree"
>;

interface ItemControlsProps extends SharedControlProps {
  readonly game: Game;
  readonly itemId: number;
  readonly controls: ItemControlsMeta;
  readonly craftState?: ItemCraftState | undefined;
  /** Anoint impact ranking. Set only for an item that the backend can rank. */
  readonly anointRanking?: AnointRanking | undefined;
  readonly runesCatalog: readonly RuneOption[];
  readonly disabled?: boolean | undefined;
  /** Why the controls are disabled. It shows above them and disables them. */
  readonly lockedReason?: string | undefined;
  readonly handlers: ItemControlHandlers;
}

const EMPTY_COUNT = 0;

function hasAnyControls(game: Game, controls: ItemControlsMeta, hasCraft: boolean): boolean {
  if (hasCraft) {
    return true;
  }
  const hasRunes = game === "poe2" && controls.rune_sockets > EMPTY_COUNT;
  const hasVariants =
    controls.variant_options.length > EMPTY_COUNT ||
    controls.alt_variants.length > EMPTY_COUNT ||
    controls.base_variant !== null ||
    controls.version !== null ||
    controls.uses_variant_groups ||
    controls.has_base_variants;
  const hasMods = controls.rollable_mods.length > EMPTY_COUNT;
  return hasRunes || hasVariants || hasMods;
}

/** Shared item crafting workbench, variant, mod-range roll, and `PoE` 2 rune socket controls. */
function ItemControls({
  game,
  buildRevision,
  loaded = false,
  itemId,
  controls,
  craftState,
  tree,
  listBaseItems,
  availableItemAffixes,
  anointRanking,
  runesCatalog,
  disabled: disabledProp = false,
  lockedReason,
  craftOpen,
  onCraftOpenChange,
  affixOpen,
  onAffixOpenChange,
  handlers,
}: ItemControlsProps): JSX.Element | undefined {
  const {
    handleApplyItemAffix,
    handleSetItemModRange,
    handleSetItemRune,
    handleSetItemVariant,
    handleSetItemVariantSlot,
    handleUpdateItemCraft,
  } = handlers;
  const canCraft = craftState !== undefined && handleUpdateItemCraft !== undefined;
  if (!hasAnyControls(game, controls, canCraft)) {
    return undefined;
  }
  const disabled = disabledProp || lockedReason !== undefined;
  return (
    <section className="item-controls" aria-label="Item controls">
      {lockedReason !== undefined && (
        <p className="muted item-controls-locked" role="status">
          {lockedReason}
        </p>
      )}
      {canCraft && (
        <ItemCraftWorkbench
          game={game}
          loaded={loaded}
          buildRevision={buildRevision}
          itemId={itemId}
          craftState={craftState}
          tree={tree}
          listBaseItems={listBaseItems}
          anointRanking={anointRanking}
          disabled={disabled}
          open={craftOpen}
          onOpenChange={onCraftOpenChange}
          affixOpen={affixOpen}
          onAffixOpenChange={onAffixOpenChange}
          availableItemAffixes={availableItemAffixes}
          onApplyAffix={handleApplyItemAffix}
          onUpdateCraft={handleUpdateItemCraft}
        />
      )}
      {game === "poe2" && (
        <RuneSocketControls
          itemId={itemId}
          runes={controls.runes}
          compatibleRunes={controls.compatible_runes}
          catalog={runesCatalog}
          disabled={disabled}
          onSetRune={handleSetItemRune}
        />
      )}
      <VariantControl
        itemId={itemId}
        controls={controls}
        disabled={disabled}
        onSetVariant={handleSetItemVariant}
        onSetVariantSlot={handleSetItemVariantSlot}
      />
      <ModRangeControls
        itemId={itemId}
        mods={controls.rollable_mods}
        disabled={disabled}
        onSetModRange={handleSetItemModRange}
      />
    </section>
  );
}

export { ItemControls };
export type { ItemControlHandlers, ItemEditContext };
