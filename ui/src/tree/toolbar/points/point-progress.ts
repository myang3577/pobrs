import type { Game } from "../../../backend/types";
import type { PlayerProgress } from "../../../backend/types/tree";

function actText(act: number | null, game: Game): string {
  if (act === null) {
    return "Endgame";
  }
  if (game === "poe2") {
    return `Act ${act}`;
  }
  return String(act);
}

function resolveProgressGame(progress: PlayerProgress, game: Game | undefined): Game {
  if (game !== undefined) {
    return game;
  }
  if (progress.quest_points === null) {
    return "poe2";
  }
  return "poe1";
}

/**
 * The tooltip of the point counts, like `pointDisplay.req` of upstream
 * `Build:EstimatePlayerProgress`: the level and act that the points need. Only `PoE` 1 counts
 * quest points, and `PoE` 2 prefixes numbered acts with `"Act "`.
 */
function progressText(progress: PlayerProgress, game?: Game): string {
  const resolvedGame = resolveProgressGame(progress, game);
  const lines = [
    `Required Level: ${progress.required_level}`,
    "Estimated Progress:",
    `Act: ${actText(progress.act, resolvedGame)}`,
  ];
  if (progress.quest_points !== null) {
    lines.push(`Questpoints: ${progress.quest_points}`);
  }
  lines.push(`Extra Skillpoints: ${progress.extra_points}`);
  if (progress.labyrinth !== null) {
    lines.push(`Labyrinth: ${progress.labyrinth}`);
  }
  return lines.join("\n");
}

export { progressText };
