import type { BuildView, GemColor, SkillGroupView } from "../../types";
import { updateItemById } from "../item-pool";

const SOCKET_COLOURS: Readonly<Record<GemColor, string>> = {
  dex: "G",
  int: "B",
  none: "W",
  str: "R",
};
const NO_SOCKETS = 0;
const ONE_SOCKET = 1;
const SOCKETS_LINE = /^Sockets:(?<sockets>[^\n]*)/mu;

function linkedGemSockets(groups: readonly SkillGroupView[], limit: number): readonly string[] {
  let available = limit;
  return groups
    .map((group) => {
      const colours = group.gems.flatMap((gem) => {
        if (available <= NO_SOCKETS || gem.color === undefined) {
          return [];
        }
        available -= ONE_SOCKET;
        return [SOCKET_COLOURS[gem.color]];
      });
      return colours.join("-");
    })
    .filter(Boolean);
}

function optimisedSocketText(groups: readonly SkillGroupView[], raw: string): string {
  const socketText = SOCKETS_LINE.exec(raw)?.groups?.["sockets"] ?? "";
  const sockets = socketText.match(/[RGBWAD]/gu) ?? [];
  const abyssal = sockets.filter((colour) => colour === "A");
  const linked = linkedGemSockets(groups, sockets.length - abyssal.length);
  const updated = [...linked, ...abyssal].join(" ");
  return raw.replace(SOCKETS_LINE, `Sockets: ${updated}`);
}

/** Rebuilds a demo item's sockets. The demo uses the socket count in the item fixture. */
function mockOptimiseSockets(build: BuildView, groupIndex: number): BuildView {
  const slot = build.skills[groupIndex]?.slot;
  const item = build.items.find((entry) => entry.slot === slot);
  if (build.game !== "poe1" || item === undefined) {
    throw new Error("a PoE 1 socket item is required");
  }
  const groups = build.skills.filter((group) => group.slot === slot);
  return updateItemById(build, item.id, optimisedSocketText(groups, item.raw));
}

export { mockOptimiseSockets };
