// Inline handlers are idiomatic React; DOM events are mutable browser objects.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { CorruptModOption, CorruptSourceOptions, Game } from "../../../../../backend/types";
import type { JSX } from "react";

const SCOURGE_UPSIDE_SLOTS = 2;
const FIRST_SLOT = 0;
const SECOND_SLOT = 1;
const ONE = 1;

interface CorruptSlotRowProps {
  readonly game: Game;
  readonly source: CorruptSourceOptions;
  readonly slotIndex: number;
  readonly mods: readonly CorruptModOption[];
  readonly selections: readonly string[];
  readonly onSelectSlot: (slotIndex: number, affixId: string) => void;
}

function slotLabel(game: Game, slotIndex: number, slotCount: number): string {
  const num = slotIndex + ONE;
  if (game === "poe2") {
    return `Enchant #${num}:`;
  }
  if (slotCount === ONE) {
    return "Implicit:";
  }
  return `Implicit #${num}:`;
}

function peerIndicesFor(source: CorruptSourceOptions, slotIndex: number): readonly number[] {
  if (source.source === "Scourge") {
    if (slotIndex < SCOURGE_UPSIDE_SLOTS) {
      return [FIRST_SLOT, SECOND_SLOT].filter((idx) => idx !== slotIndex);
    }
    const count = Math.max(FIRST_SLOT, source.slot_count - SCOURGE_UPSIDE_SLOTS);
    return Array.from({ length: count }, (_unused, offset) => offset + SCOURGE_UPSIDE_SLOTS).filter(
      (idx) => idx !== slotIndex,
    );
  }
  return Array.from({ length: source.slot_count }, (_unused, idx) => idx).filter(
    (idx) => idx !== slotIndex,
  );
}

/** One Implicit #N / Enchant #N selector row with peer group exclusion. */
function CorruptSlotRow({
  game,
  source,
  slotIndex,
  mods,
  selections,
  onSelectSlot,
}: CorruptSlotRowProps): JSX.Element {
  const peerIndices = peerIndicesFor(source, slotIndex);
  const blockedGroups = new Set(
    peerIndices
      .map((peerIdx) => {
        const peerId = selections[peerIdx];
        return mods.find((mod) => mod.id === peerId)?.group;
      })
      .filter((group): group is string => group !== undefined),
  );
  const currentId = selections[slotIndex] ?? "";
  const available = mods.filter((mod) => mod.id === currentId || !blockedGroups.has(mod.group));
  return (
    <label className="item-control-row">
      <span>{slotLabel(game, slotIndex, source.slot_count)}</span>
      <select
        value={currentId}
        onChange={(event) => {
          onSelectSlot(slotIndex, event.target.value);
        }}
      >
        <option value="">None</option>
        {available.map((mod) => (
          <option key={mod.id} value={mod.id}>
            {mod.label}
          </option>
        ))}
      </select>
    </label>
  );
}

export { CorruptSlotRow };
