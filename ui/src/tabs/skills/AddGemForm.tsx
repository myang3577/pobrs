// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { AddGemInput, GemOption } from "../../backend/types";
import type { JSX, SyntheticEvent } from "react";
import type { GameList } from "../use-game-list";
import { GemNumberField } from "./GemNumberField";
import { GemPicker } from "./GemPicker";
import { useState } from "react";

interface AddGemFormProps {
  readonly groupIndex: number;
  readonly groupTitle: string;
  readonly gems: GameList<GemOption>;
  readonly onAddGem: (input: AddGemInput) => Promise<boolean>;
}

function parseBoundedInt(raw: string, fallback: number, bounds: readonly [number, number]): number {
  if (raw.trim() === "") {
    return fallback;
  }
  const parsed = Number(raw);
  if (!Number.isFinite(parsed)) {
    return fallback;
  }
  const [min, max] = bounds;
  return Math.min(max, Math.max(min, Math.round(parsed)));
}

/**
 * Inline form to add a gem with level and quality to a skill group. Browse Gems opens a list of
 * the gems of the game. Choosing a gem fills the name and level.
 */
function AddGemForm({ groupIndex, groupTitle, gems, onAddGem }: AddGemFormProps): JSX.Element {
  const [name, setName] = useState("");
  const [level, setLevel] = useState("20");
  const [quality, setQuality] = useState("0");
  const [browsing, setBrowsing] = useState(false);

  async function handleSubmit(event: SyntheticEvent): Promise<void> {
    event.preventDefault();
    const trimmed = name.trim();
    if (trimmed === "") {
      return;
    }
    const ok = await onAddGem({
      groupIndex,
      level: parseBoundedInt(level, 20, [1, 40]),
      nameSpec: trimmed,
      quality: parseBoundedInt(quality, 0, [0, 100]),
    });
    if (ok) {
      setName("");
    }
  }

  return (
    <>
      <form
        className="add-gem-form"
        onSubmit={(event) => {
          void handleSubmit(event);
        }}
      >
        <input
          type="text"
          aria-label={`Gem name for ${groupTitle}`}
          value={name}
          placeholder="Gem name"
          onChange={(event) => {
            setName(event.target.value);
          }}
        />
        <GemNumberField
          caption="Lv"
          label={`Gem level for ${groupTitle}`}
          min={1}
          max={40}
          value={level}
          onChange={setLevel}
        />
        <GemNumberField
          caption="Q"
          label={`Gem quality for ${groupTitle}`}
          min={0}
          max={100}
          value={quality}
          onChange={setQuality}
        />
        <button type="submit" disabled={name.trim() === ""}>
          + Add Gem
        </button>
        <button
          type="button"
          aria-expanded={browsing}
          aria-label={`Browse gems for ${groupTitle}`}
          onClick={() => {
            setBrowsing(!browsing);
          }}
        >
          Browse Gems
        </button>
      </form>
      {browsing && (
        <GemPicker
          groupTitle={groupTitle}
          gems={gems}
          onPick={(gem) => {
            setName(gem.name);
            setLevel(String(gem.default_level));
          }}
        />
      )}
    </>
  );
}

export { AddGemForm };
