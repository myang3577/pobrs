// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { AddGemInput, GemOption, SupportRankEntry } from "../../backend/types";
import type { JSX, SyntheticEvent } from "react";
import { useRef, useState } from "react";
import type { GameList } from "../use-game-list";
import { GemNumberField } from "./GemNumberField";
import { GemPicker } from "./GemPicker";
import type { SupportRanker } from "./ranking/format-rank";

interface AddGemFormProps {
  readonly groupIndex: number;
  readonly groupTitle: string;
  readonly gems: GameList<GemOption>;
  readonly ranker: SupportRanker;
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

/** The ids of the picked gem. A typed name that differs from the picked gem drops them. */
function pickedIds(
  picked: GemOption | undefined,
  name: string,
): Pick<AddGemInput, "gemId" | "skillId"> {
  if (picked?.name !== name) {
    return {};
  }
  return { gemId: picked.gem_id, skillId: picked.skill_id };
}

/** The add gem input of a ranked support, at the level and quality of its evaluation. */
function rankedInput(groupIndex: number, entry: SupportRankEntry): AddGemInput {
  return {
    gemId: entry.gem_id,
    groupIndex,
    level: entry.level,
    nameSpec: entry.name,
    quality: entry.quality,
    skillId: entry.skill_id,
  };
}

/**
 * Adds a ranked support at once. While it is added, `adding` is true and the ranked rows are
 * disabled, so a double click adds it only once.
 */
function useRankedAdd(
  groupIndex: number,
  onAddGem: AddGemFormProps["onAddGem"],
): { readonly adding: boolean; readonly handleAdd: (entry: SupportRankEntry) => void } {
  const [adding, setAdding] = useState(false);
  const inFlight = useRef(false);
  async function addRanked(entry: SupportRankEntry): Promise<void> {
    inFlight.current = true;
    setAdding(true);
    try {
      await onAddGem(rankedInput(groupIndex, entry));
    } finally {
      inFlight.current = false;
      setAdding(false);
    }
  }
  return {
    adding,
    handleAdd: (entry) => {
      if (!inFlight.current) {
        void addRanked(entry);
      }
    },
  };
}

/**
 * Inline form to add a gem with level and quality to a skill group. Browse Gems opens a list of
 * the gems of the game. Choosing a gem fills the name and level. Choosing a ranked support adds
 * it at once.
 */
function AddGemForm({
  groupIndex,
  groupTitle,
  gems,
  ranker,
  onAddGem,
}: AddGemFormProps): JSX.Element {
  const [name, setName] = useState("");
  // The gem chosen in the browser. Gems can share a name, so the ids tell which one to add.
  const [picked, setPicked] = useState<GemOption>();
  const [level, setLevel] = useState("20");
  const [quality, setQuality] = useState("0");
  const [browsing, setBrowsing] = useState(false);
  const ranked = useRankedAdd(groupIndex, onAddGem);

  async function handleSubmit(event: SyntheticEvent): Promise<void> {
    event.preventDefault();
    const trimmed = name.trim();
    if (trimmed === "") {
      return;
    }
    const ok = await onAddGem({
      ...pickedIds(picked, trimmed),
      groupIndex,
      level: parseBoundedInt(level, 20, [1, 40]),
      nameSpec: trimmed,
      quality: parseBoundedInt(quality, 0, [0, 100]),
    });
    if (ok) {
      setName("");
      setPicked(undefined);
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
            setPicked(undefined);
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
          groupIndex={groupIndex}
          groupTitle={groupTitle}
          gems={gems}
          ranker={ranker}
          onPick={(gem) => {
            setName(gem.name);
            setPicked(gem);
            setLevel(String(gem.default_level));
          }}
          addingRanked={ranked.adding}
          onAddRanked={ranked.handleAdd}
        />
      )}
    </>
  );
}

export { AddGemForm };
