// Short ternaries pick the weights and the text of a row.
/* oxlint-disable eslint/no-ternary */

import { rowOf, rowWeights, withAddedRow, withNodeWeights } from "../saved/search-rows";
import type { NodeWeights } from "../saved/search-rows";
import type { TimelessModOption } from "../../../../backend/types";
import { useState } from "react";

/** Upstream's sliders start at 1, 1, and 0. */
const FIRST_WEIGHTS: NodeWeights = { minimum: 0, primary: 1, secondary: 1 };
const ONE_STAT = 1;
const NO_WEIGHT = 0;

/** The list that the sliders edit: the shown one, `Desired Nodes` or `Fallback Nodes`. */
interface ShownList {
  readonly text: string;
  readonly onText: (text: string) => void;
}

interface NodeWeightControls {
  readonly weights: NodeWeights;
  /** The passive of `Search for Node`. `undefined` is `...`. */
  readonly selected: TimelessModOption | undefined;
  /** Whether the passive has a second stat for `Secondary Node Weight`. */
  readonly secondaryEnabled: boolean;
  readonly handleSelect: (id: string) => void;
  readonly handleWeights: (patch: Partial<NodeWeights>) => void;
}

/** Whether a passive has a second stat. A total stat has no stat line of its own. */
function hasSecondStat(mod: TimelessModOption): boolean {
  return !mod.id.startsWith("total_") && mod.stat_lines.length > ONE_STAT;
}

/**
 * The weights after the user selects `mod` (`nodeSelect`): the weights of its row, or the weights
 * of the sliders and a new row. A passive with one stat has no secondary weight.
 */
function selectedWeights(
  mod: TimelessModOption,
  weights: NodeWeights,
  shown: ShownList,
): { readonly weights: NodeWeights; readonly text: string | undefined } {
  const secondary = hasSecondStat(mod) ? undefined : NO_WEIGHT;
  const row = rowOf(shown.text, mod.id);
  if (row !== undefined) {
    return { text: undefined, weights: rowWeights(row, secondary) };
  }
  const base = { ...weights, secondary: secondary ?? weights.secondary };
  return { text: withAddedRow(shown.text, mod.id, base), weights: base };
}

/** The list after a slider moves: the row of the selected passive gets the weights. */
function weightedText(
  selected: TimelessModOption | undefined,
  weights: NodeWeights,
  shown: ShownList,
): string | undefined {
  if (selected === undefined) {
    return undefined;
  }
  const text = withNodeWeights(shown.text, selected.id, weights);
  return text === shown.text ? undefined : text;
}

interface Selection {
  readonly id: string;
  readonly jewelType: number;
}

/** The passive of `Search for Node`. A new jewel type selects `...` again. */
function selectedMod(
  selection: Selection | undefined,
  mods: readonly TimelessModOption[],
  jewelType: number,
): TimelessModOption | undefined {
  if (selection?.jewelType !== jewelType) {
    return undefined;
  }
  return mods.find((mod) => mod.id === selection.id);
}

/**
 * `Search for Node` and the three weight sliders of upstream's finder. Selecting a passive adds
 * its row to the shown list with the weights of the sliders, or reads the weights of its row; a
 * slider then writes the row of the selected passive.
 */
function useNodeWeights(
  mods: readonly TimelessModOption[],
  jewelType: number,
  shown: ShownList,
): NodeWeightControls {
  const [weights, setWeights] = useState(FIRST_WEIGHTS);
  const [selection, setSelection] = useState<Selection>();
  const selected = selectedMod(selection, mods, jewelType);
  function write(text: string | undefined): void {
    if (text !== undefined) {
      shown.onText(text);
    }
  }
  return {
    handleSelect: (id) => {
      setSelection({ id, jewelType });
      const mod = mods.find((entry) => entry.id === id);
      if (mod !== undefined) {
        const next = selectedWeights(mod, weights, shown);
        setWeights(next.weights);
        write(next.text);
      }
    },
    handleWeights: (patch) => {
      const next = { ...weights, ...patch };
      setWeights(next);
      write(weightedText(selected, next, shown));
    },
    secondaryEnabled: selected === undefined || hasSecondStat(selected),
    selected,
    weights,
  };
}

export { useNodeWeights };
export type { NodeWeightControls };
