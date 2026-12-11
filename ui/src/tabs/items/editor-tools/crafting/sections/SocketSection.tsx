// Inline handlers are idiomatic React; socket limits read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */

// Props carry readonly craft state.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game, ItemCraftPatch, ItemCraftState } from "../../../../../backend/types";
import type { JSX } from "react";
import { useState } from "react";

const POE1_SOCKET_PRESETS: readonly { readonly label: string; readonly sockets: string }[] = [
  { label: "6L", sockets: "R-G-B-R-G-B" },
  { label: "4L", sockets: "R-G-B-R" },
  { label: "Clear", sockets: "" },
];

const POE2_MAX_RUNE_SOCKETS = 6;

function poe2SocketCountOf(sockets: string): number {
  return Math.min(POE2_MAX_RUNE_SOCKETS, (sockets.toUpperCase().match(/S/gu) ?? []).length);
}

interface SocketSectionProps {
  readonly game: Game;
  readonly craftState: ItemCraftState;
  readonly disabled: boolean;
  readonly onPatch: (patch: ItemCraftPatch) => Promise<boolean>;
}

/** `PoE` 1 socket layout editor with presets, or `PoE` 2 `0..=6` rune socket selector. */
function SocketSection({ game, craftState, disabled, onPatch }: SocketSectionProps): JSX.Element {
  const [socketsDraft, setSocketsDraft] = useState(craftState.sockets);
  const [tracked, setTracked] = useState(craftState.sockets);
  if (tracked !== craftState.sockets) {
    setTracked(craftState.sockets);
    setSocketsDraft(craftState.sockets);
  }

  async function commitSockets(): Promise<void> {
    const trimmed = socketsDraft.trim();
    if (trimmed !== craftState.sockets) {
      const ok = await onPatch({ sockets: trimmed });
      if (!ok) {
        setSocketsDraft(craftState.sockets);
      }
      return;
    }
    setSocketsDraft(craftState.sockets);
  }

  async function applyPreset(sockets: string): Promise<void> {
    setSocketsDraft(sockets);
    const ok = await onPatch({ sockets });
    if (!ok) {
      setSocketsDraft(craftState.sockets);
    }
  }

  if (game === "poe2") {
    return (
      <div className="craft-subsection" aria-label="Socket controls">
        <label className="item-control-row">
          <span>Rune Sockets</span>
          <select
            aria-label="PoE 2 rune socket count"
            value={String(poe2SocketCountOf(craftState.sockets))}
            disabled={disabled}
            onChange={(event) => {
              const count = Math.trunc(Number(event.target.value));
              if (Number.isFinite(count) && count >= 0 && count <= POE2_MAX_RUNE_SOCKETS) {
                void onPatch({ sockets: Array.from({ length: count }, () => "S").join(" ") });
              }
            }}
          >
            {Array.from({ length: POE2_MAX_RUNE_SOCKETS + 1 }, (_unused, count) => (
              <option key={count} value={String(count)}>
                {count}
              </option>
            ))}
          </select>
        </label>
      </div>
    );
  }

  return (
    <div className="craft-subsection" aria-label="Socket controls">
      <div className="craft-row">
        <label className="item-control-row">
          <span>Sockets</span>
          <input
            type="text"
            aria-label="Item sockets"
            placeholder="R-G-B-W-A"
            value={socketsDraft}
            disabled={disabled}
            onChange={(event) => {
              setSocketsDraft(event.target.value);
            }}
            onBlur={() => {
              void commitSockets();
            }}
            onKeyDown={(event) => {
              if (event.key === "Enter") {
                event.preventDefault();
                void commitSockets();
              }
            }}
          />
        </label>
        {POE1_SOCKET_PRESETS.map((preset) => (
          <button
            key={preset.label}
            type="button"
            disabled={disabled}
            aria-label={`Set sockets ${preset.label}`}
            onClick={() => {
              void applyPreset(preset.sockets);
            }}
          >
            {preset.label}
          </button>
        ))}
      </div>
    </div>
  );
}

export { SocketSection };
