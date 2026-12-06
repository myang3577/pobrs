// Props carry readonly control metadata and rune catalogs.

import type { Game, ItemControlsMeta, RuneOption } from "../../backend/types";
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
  readonly handleSetItemModRange: (
    itemId: number,
    lineId: number,
    value: number,
  ) => Promise<boolean>;
}

interface ItemControlsProps {
  readonly game: Game;
  readonly itemId: number;
  readonly controls: ItemControlsMeta;
  readonly runesCatalog: readonly RuneOption[];
  readonly disabled?: boolean | undefined;
  /** Why the controls are disabled. It shows above them and disables them. */
  readonly lockedReason?: string | undefined;
  readonly handlers: ItemControlHandlers;
}

const EMPTY_COUNT = 0;

function hasAnyControls(game: Game, controls: ItemControlsMeta): boolean {
  const hasRunes = game === "poe2" && controls.rune_sockets > EMPTY_COUNT;
  const hasVariants =
    controls.variant_options.length > EMPTY_COUNT ||
    controls.uses_variant_groups ||
    controls.has_base_variants;
  const hasMods = controls.rollable_mods.length > EMPTY_COUNT;
  return hasRunes || hasVariants || hasMods;
}

/** Shared item variant, mod-range roll, and `PoE` 2 rune socket controls by stable item ID. */
function ItemControls({
  game,
  itemId,
  controls,
  runesCatalog,
  disabled: disabledProp = false,
  lockedReason,
  handlers,
}: ItemControlsProps): JSX.Element | undefined {
  if (!hasAnyControls(game, controls)) {
    return undefined;
  }
  const disabled = disabledProp || lockedReason !== undefined;
  const { handleSetItemModRange, handleSetItemRune, handleSetItemVariant } = handlers;
  return (
    <section className="item-controls" aria-label="Item controls">
      {lockedReason !== undefined && (
        <p className="muted item-controls-locked" role="status">
          {lockedReason}
        </p>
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
export type { ItemControlHandlers };
