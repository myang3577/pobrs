import type { PlayerProgress } from "../../../backend/types/tree";

function actText(act: number | null): string {
  if (act === null) {
    return "Endgame";
  }
  return String(act);
}

/**
 * The tooltip of the point counts, like `pointDisplay.req` of upstream
 * `Build:EstimatePlayerProgress`: the level and act that the points need. Only `PoE` 1 counts
 * quest points.
 */
function progressText(progress: PlayerProgress): string {
  const lines = [
    `Required Level: ${progress.required_level}`,
    "Estimated Progress:",
    `Act: ${actText(progress.act)}`,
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
