// Null mirrors Rust Option<T> view fields.
/* oxlint-disable unicorn/no-null */

import type {
  BuildView,
  GemColor,
  GemView,
  ItemSockets,
  OptimiseSockets,
  SkillGroupView,
} from "../../types";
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

/** The socket letters of an item text. */
function socketLetters(raw: string): readonly string[] {
  const socketText = SOCKETS_LINE.exec(raw)?.groups?.["sockets"] ?? "";
  return socketText.match(/[RGBWAD]/gu) ?? [];
}

/** The socket colour of a gem and the index of its socket. */
interface PlacedGem {
  readonly colour: string;
  readonly index: number;
}

/** The socket colour of a gem with a color, at its socket index. */
function gemSocket(gem: GemView, index: number): readonly PlacedGem[] {
  if (gem.color === undefined) {
    return [];
  }
  return [{ colour: SOCKET_COLOURS[gem.color], index }];
}

/**
 * The Optimise Sockets button of the groups in `slot`: on when a gem is not in a socket of its
 * color. A white gem matches no socket. The demo item has no socket limit, so its own sockets
 * are the limit.
 */
function slotOptimiseSockets(build: BuildView, slot: string): OptimiseSockets {
  const item = build.items.find((entry) => entry.slot === slot);
  if (item === undefined || !SOCKETS_LINE.test(item.raw)) {
    return "hidden";
  }
  const sockets = socketLetters(item.raw);
  const free = sockets.filter((colour) => colour !== "A").length;
  // Each gem with a color, at the index of its socket, up to the free sockets.
  const placed = build.skills
    .filter((group) => group.slot === slot)
    .flatMap((group) => group.gems)
    .flatMap((gem, index) => gemSocket(gem, index))
    .slice(NO_SOCKETS, free);
  const unmatched = placed.some((gem) => gem.colour === "W" || sockets[gem.index] !== gem.colour);
  if (unmatched) {
    return "enabled";
  }
  return "disabled";
}

/** The Optimise Sockets button of a group. */
function groupOptimiseSockets(build: BuildView, group: SkillGroupView): OptimiseSockets {
  if (build.game !== "poe1" || group.slot === null) {
    return "hidden";
  }
  return slotOptimiseSockets(build, group.slot);
}

/**
 * The `Item sockets:` line of a group, as upstream `GetSocketDescriptionLine` writes it. The demo
 * has no bases, so an item without a `Sockets:` line cannot have sockets.
 */
function groupItemSockets(build: BuildView, group: SkillGroupView): ItemSockets | null {
  const item = build.items.find((entry) => entry.slot === group.slot);
  if (build.game !== "poe1" || group.slot === null || item === undefined) {
    return null;
  }
  const text = SOCKETS_LINE.exec(item.raw)?.groups?.["sockets"];
  if (text === undefined) {
    return { kind: "cannot_have_sockets" };
  }
  const links = text.trim().split(/\s+/u);
  return { kind: "sockets", line: links.map((link) => link.replaceAll("-", "=")).join("  ") };
}

/** Sets the Optimise Sockets button and the item sockets of each group, as the Rust view does. */
function withOptimiseSockets(build: BuildView): BuildView {
  const changed = build.skills.some(
    (group) =>
      group.optimise_sockets !== groupOptimiseSockets(build, group) ||
      JSON.stringify(group.item_sockets) !== JSON.stringify(groupItemSockets(build, group)),
  );
  if (!changed) {
    return build;
  }
  const skills = build.skills.map((group): SkillGroupView => ({
    ...group,
    item_sockets: groupItemSockets(build, group),
    optimise_sockets: groupOptimiseSockets(build, group),
  }));
  return { ...build, skills };
}

function optimisedSocketText(groups: readonly SkillGroupView[], raw: string): string {
  const sockets = socketLetters(raw);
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

export { mockOptimiseSockets, withOptimiseSockets };
