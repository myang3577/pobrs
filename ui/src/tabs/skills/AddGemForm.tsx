// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { AddGemInput, GemOption, GemRankEntry } from "../../backend/types";
import type { JSX, SyntheticEvent } from "react";
import { useRef, useState } from "react";
import type { GameList } from "../use-game-list";
import { GemNumberField } from "./GemNumberField";
import { GemPicker } from "./picker/GemPicker";
import type { GemRanker } from "./ranking/format-rank";

interface AddGemFormProps {
  readonly groupIndex: number;
  readonly groupTitle: string;
  readonly gems: GameList<GemOption>;
  readonly ranker: GemRanker;
  readonly onAddGem: (input: AddGemInput) => Promise<boolean>;
}

/**
 * The whole number of `raw` in `bounds`, or `undefined` for an empty or invalid box: the backend
 * then uses the default of the Gem Options.
 */
function parseBoundedInt(raw: string, bounds: readonly [number, number]): number | undefined {
  const parsed = Number(raw);
  if (raw.trim() === "" || !Number.isFinite(parsed)) {
    return undefined;
  }
  const [min, max] = bounds;
  return Math.min(max, Math.max(min, Math.round(parsed)));
}

/** The level and quality fields of an add gem input. An empty box sends no field. */
function levelAndQuality(level: string, quality: string): Pick<AddGemInput, "level" | "quality"> {
  const fields: { level?: number; quality?: number } = {};
  const parsedLevel = parseBoundedInt(level, [1, 40]);
  const parsedQuality = parseBoundedInt(quality, [0, 100]);
  if (parsedLevel !== undefined) {
    fields.level = parsedLevel;
  }
  if (parsedQuality !== undefined) {
    fields.quality = parsedQuality;
  }
  return fields;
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

/** The add gem input of a ranked gem, at the level and quality of its evaluation. */
function rankedInput(groupIndex: number, entry: GemRankEntry): AddGemInput {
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
 * Adds a ranked gem at once. While it is added, `adding` is true and the ranked rows are
 * disabled, so a double click adds it only once.
 */
function useRankedAdd(
  groupIndex: number,
  onAddGem: AddGemFormProps["onAddGem"],
): { readonly adding: boolean; readonly handleAdd: (entry: GemRankEntry) => void } {
  const [adding, setAdding] = useState(false);
  const inFlight = useRef(false);
  async function addRanked(entry: GemRankEntry): Promise<void> {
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
 * Inline form to add a gem with level and quality to a skill group. An empty level or quality is
 * the default of the Gem Options. Browse Gems opens a list of the gems of the game. Choosing a gem
 * fills the name. Choosing a ranked gem adds it at once.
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
  const [level, setLevel] = useState("");
  const [quality, setQuality] = useState("");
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
      ...levelAndQuality(level, quality),
      groupIndex,
      nameSpec: trimmed,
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
          data-gem-name-input="true"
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
          placeholder="default"
          value={level}
          onChange={setLevel}
        />
        <GemNumberField
          caption="Q"
          label={`Gem quality for ${groupTitle}`}
          min={0}
          max={100}
          placeholder={String(ranker.visibility.options.default_gem_quality)}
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
          }}
          addingRanked={ranked.adding}
          onAddRanked={ranked.handleAdd}
        />
      )}
    </>
  );
}

export { AddGemForm };
