// The slot rows of the Items view of the Compare tab, in the order of upstream `DrawItems`.

// Slot positions and socket numbers read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { BuildView, ComparedItemPlace, Game } from "../../../backend/types";

/** An item on one side of a row. */
interface ItemSide {
  readonly id: number;
  /** Name as the item list shows it, for example `Doom Bite — Steel Ring`. */
  readonly title: string;
  readonly raw: string;
  /** Rarity in lower case, for example `rare`. */
  readonly rarity: string;
  /** Whether the item is in a tree socket that the build does not allocate. */
  readonly unallocated: boolean;
}

/** A slot or a jewel socket with the item of each build. */
interface ItemRow {
  readonly key: string;
  readonly label: string;
  /** Where the copy of the compared item goes. */
  readonly place: ComparedItemPlace;
  readonly primary: ItemSide | undefined;
  readonly compared: ItemSide | undefined;
  /** Whether the active build has no such slot, so the compared item cannot be equipped. */
  readonly slotMissing: boolean;
}

const BASE_SLOTS: Readonly<Record<Game, readonly string[]>> = {
  poe1: [
    "Weapon 1",
    "Weapon 2",
    "Weapon 1 Swap",
    "Weapon 2 Swap",
    "Helmet",
    "Body Armour",
    "Gloves",
    "Boots",
    "Amulet",
    "Ring 1",
    "Ring 2",
    "Belt",
    "Flask 1",
    "Flask 2",
    "Flask 3",
    "Flask 4",
    "Flask 5",
  ],
  poe2: [
    "Weapon 1",
    "Weapon 2",
    "Weapon 1 Swap",
    "Weapon 2 Swap",
    "Helmet",
    "Body Armour",
    "Gloves",
    "Boots",
    "Amulet",
    "Ring 1",
    "Ring 2",
    "Belt",
    "Flask 1",
    "Flask 2",
    "Charm 1",
    "Charm 2",
    "Charm 3",
  ],
};

/** Where `ShouldShowRing3` puts Ring 3 (`t_insert(baseSlots, 10 or 12, ...)` of upstream). */
const RING3_POSITION: Readonly<Record<Game, number>> = { poe1: 9, poe2: 11 };

/** Where PoE 2 inserts set 3 weapon slots (`t_insert(baseSlots, 5..6, ...)` of upstream). */
const SET3_POSITION = 4;

/** Gear whose abyssal sockets upstream `AddAbyssSockets` lists, in order. */
const ABYSS_PARENTS = [
  "Weapon 1",
  "Weapon 2",
  "Weapon 1 Swap",
  "Weapon 2 Swap",
  "Helmet",
  "Body Armour",
  "Gloves",
  "Boots",
  "Belt",
];
const MAX_GEAR_SOCKETS = 6;

const RARITY_LINE = /^Rarity:\s*(?<rarity>\w+)/mu;

function rarityOf(raw: string): string {
  return (RARITY_LINE.exec(raw)?.groups?.["rarity"] ?? "normal").toLowerCase();
}

function sideOf(item: Pick<ItemSide, "id" | "raw" | "title">, unallocated: boolean): ItemSide {
  return { id: item.id, rarity: rarityOf(item.raw), raw: item.raw, title: item.title, unallocated };
}

function slotItem(build: BuildView, slot: string): ItemSide | undefined {
  const item = build.items.find((entry) => entry.slot === slot);
  if (item === undefined) {
    return undefined;
  }
  return sideOf(item, false);
}

/** The jewel in the tree socket `node` of `build`, allocated or not. */
function socketItem(build: BuildView, node: number): ItemSide | undefined {
  const allocated = build.jewel_sockets.find((socket) => socket.node_id === node);
  const socket =
    allocated ?? build.unallocated_jewel_sockets.find((entry) => entry.node_id === node);
  const item = build.jewel_items.find((jewel) => jewel.id === socket?.item_id);
  if (item === undefined) {
    return undefined;
  }
  return sideOf(item, allocated === undefined);
}

function slotRow(primary: BuildView, compared: BuildView, slot: string): ItemRow {
  return {
    compared: slotItem(compared, slot),
    key: slot,
    label: slot,
    place: { slot },
    primary: slotItem(primary, slot),
    slotMissing: !primary.equipment_slots.includes(slot),
  };
}

function gearSocketName(game: Game, parent: string, number: number): string {
  const kind = { poe1: "Abyssal", poe2: "Jewel" }[game];
  return `${parent} ${kind} Socket ${number}`;
}

/** The gear sockets of `parents` that either build has. */
function gearSockets(
  primary: BuildView,
  compared: BuildView,
  parents: readonly string[],
): string[] {
  const shown = new Set([...primary.equipment_slots, ...compared.equipment_slots]);
  return parents.flatMap((parent) =>
    Array.from({ length: MAX_GEAR_SOCKETS }, (_unused, index) =>
      gearSocketName(primary.game, parent, index + 1),
    ).filter((name) => shown.has(name)),
  );
}

/** Optional slots shown when either build has them: Ring 3, and PoE 2 Prospero's Coins. */
function optionalSlots(game: Game, primary: BuildView, compared: BuildView): string[] {
  function has(slot: string): boolean {
    return primary.equipment_slots.includes(slot) || compared.equipment_slots.includes(slot);
  }
  const extra: string[] = [];
  if (has("Ring 3")) {
    extra.push("Ring 3");
  }
  if (game === "poe2" && has("Prospero's Coin 1")) {
    extra.push("Prospero's Coin 1", "Prospero's Coin 2");
  }
  return extra;
}

/**
 * The equipment rows: base slots, Ring 3 and Prospero's Coins when either build has them, and
 * gear sockets.
 */
function equipmentRows(primary: BuildView, compared: BuildView): ItemRow[] {
  const { game } = primary;
  const slots = [...BASE_SLOTS[game]];
  slots.splice(RING3_POSITION[game], 0, ...optionalSlots(game, primary, compared));
  if (
    game === "poe2" &&
    (primary.weapon_set_count === 3 ||
      compared.weapon_set_count === 3 ||
      primary.equipment_slots.includes("Weapon 1 Set 3") ||
      compared.equipment_slots.includes("Weapon 1 Set 3"))
  ) {
    slots.splice(SET3_POSITION, 0, "Weapon 1 Set 3", "Weapon 2 Set 3");
  }
  if (game === "poe1") {
    const sockets = gearSockets(primary, compared, ABYSS_PARENTS);
    return [...slots, ...sockets].map((slot) => slotRow(primary, compared, slot));
  }
  // PoE 2 lists the sockets of an item under its slot.
  return slots.flatMap((slot) =>
    [slot, ...gearSockets(primary, compared, [slot])].map((name) =>
      slotRow(primary, compared, name),
    ),
  );
}

/** `Socket #<n>` of an allocated socket of `build`, as upstream labels the jewel sockets. */
function socketLabel(build: BuildView, node: number): string | undefined {
  const position = build.jewel_sockets.findIndex((socket) => socket.node_id === node);
  if (position === -1) {
    return undefined;
  }
  return `Socket #${position + 1}`;
}

/**
 * The tree jewel rows of `GetJewelComparisonSlots`: sockets with a jewel in either build, allocated
 * or not.
 */
function jewelRows(primary: BuildView, compared: BuildView): ItemRow[] {
  const nodes = new Set(
    [
      primary.jewel_sockets,
      primary.unallocated_jewel_sockets,
      compared.jewel_sockets,
      compared.unallocated_jewel_sockets,
    ]
      .flat()
      .filter((socket) => socket.item_id !== null)
      .map((socket) => socket.node_id),
  );
  return [...nodes]
    .toSorted((left, right) => left - right)
    .flatMap((node) => {
      const own = socketItem(primary, node);
      const other = socketItem(compared, node);
      if (own === undefined && other === undefined) {
        return [];
      }
      const label = socketLabel(primary, node) ?? socketLabel(compared, node) ?? `Jewel ${node}`;
      return [
        {
          compared: other,
          key: `socket-${node}`,
          label,
          place: { socket: node },
          primary: own,
          slotMissing: false,
        },
      ];
    });
}

export { equipmentRows, jewelRows };
export type { ItemRow, ItemSide };
