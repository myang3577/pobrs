// Act levels, quest points, and lab levels are upstream table values.
/* oxlint-disable eslint/no-magic-numbers */

// Fixtures mirror the JSON that the Rust commands return, including null.
/* oxlint-disable unicorn/no-null */

import type { Labyrinth, PlayerProgress } from "../../types/tree";
import type { Game } from "../../types";

/** Level and quest points at the start of each act, from upstream `Build.lua`. */
const ACTS: Readonly<Record<Game, readonly (readonly [number, number])[]>> = {
  poe1: [
    [1, 0],
    [12, 2],
    [22, 4],
    [32, 6],
    [40, 7],
    [44, 9],
    [50, 12],
    [54, 15],
    [60, 18],
    [64, 20],
    [67, 23],
  ],
  poe2: [
    [1, 0],
    [12, 4],
    [28, 8],
    [44, 12],
    [51, 16],
    [64, 22],
    [62, 24],
  ],
};

/** The refund price of one passive point at level 80 of `PoE` 1. */
const MOCK_GOLD_PER_POINT = 3400;

function labyrinthFor(level: number): Labyrinth | null {
  if (level < 33 || level >= 90) {
    return null;
  }
  if (level < 55) {
    return "Normal Lab";
  }
  if (level < 68) {
    return "Cruel Lab";
  }
  if (level < 75) {
    return "Merciless Lab";
  }
  return "Uber Lab";
}

/** The required level and the act index of `points`, like `pob-app` `estimate_progress`. */
function levelAndAct(game: Game, points: number): readonly [number, number] {
  const acts = ACTS[game];
  for (const [index, [actLevel, questPoints]] of acts.entries()) {
    const level = Math.min(Math.max(points + 1 - questPoints, actLevel), 100);
    const next = acts[index + 1];
    if (next === undefined || level <= next[0]) {
      return [level, index];
    }
  }
  return [1, 0];
}

/** The act of `PoE` 1 progress: `null` from level 90 and after act 10. */
function poe1Progress(base: PlayerProgress, act: number, index: number): PlayerProgress {
  const questPoints = ACTS.poe1[index]?.[1] ?? 0;
  if (base.required_level < 90 && act <= 10) {
    return { ...base, act, quest_points: questPoints };
  }
  return { ...base, quest_points: questPoints };
}

/** The estimated progress of `points` passive points without extra points. */
function mockProgress(game: Game, points: number): PlayerProgress {
  const [level, index] = levelAndAct(game, points);
  const act = index + 1;
  const base = {
    act: null,
    extra_points: 0,
    labyrinth: labyrinthFor(level),
    quest_points: null,
    required_level: level,
  };
  if (game === "poe1") {
    return poe1Progress(base, act, index);
  }
  if (act < ACTS.poe2.length) {
    return { ...base, act };
  }
  return base;
}

export { MOCK_GOLD_PER_POINT, mockProgress };
