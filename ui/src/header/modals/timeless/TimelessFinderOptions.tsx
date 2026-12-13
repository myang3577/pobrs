// React component props include function types.
/* oxlint-disable typescript/prefer-readonly-parameter-types */
/* oxlint-disable react-perf/jsx-no-new-function-as-prop, eslint/no-ternary */

import { PROTECTING_TYPES, RECLAIMED_MALEVOLENCE, TimelessNodeFilter } from "./TimelessNodeFilter";
import type {
  SavedTimelessFinder,
  TimelessFinderCatalog,
  TimelessSocketOption,
} from "../../../backend/types";
import type { JSX } from "react";
import type { TimelessNodeOption } from "../../../backend/types/timeless";

interface FinderOptions {
  readonly jewelType: number;
  readonly conqueror: string;
  readonly socketId: number | undefined;
  readonly allocatedOnly: boolean;
  /** Unallocated passives within this many points count too (`Node Distance`). */
  readonly nodeDistance: number;
  /** Allocated passives that a seed must not replace. */
  readonly protectedNodes: readonly number[];
}

const MILITANT_FAITH = 4;
/** The saved position of the first entry of a list. */
const FIRST_POSITION = 1;

/** Upstream's `devotionVariants`, in list order. The build saves the position, from 1. */
const DEVOTION_MODIFIERS = [
  "Any",
  "Totem Damage",
  "Brand Damage",
  "Channelling Damage",
  "Area Damage",
  "Elemental Damage",
  "Elemental Resistances",
  "Effect of non-Damaging Ailments",
  "Elemental Ailment Duration",
  "Duration of Curses",
  "Minion Attack and Cast Speed",
  "Minions Accuracy Rating",
  "Mana Regen",
  "Mana Cost (legacy)",
  "Mana Cost Efficiency",
  "Non-Curse Aura Effect",
  "Defences from Shield",
] as const;

/** The options that the build saves and the seed search does not read, and their save. */
interface SavedOptions {
  readonly saved: SavedTimelessFinder;
  readonly onSave: (fields: Partial<SavedTimelessFinder>) => void;
}

/**
 * A Devotion modifier of Militant Faith. Upstream's trade search reads them; `pobrs` only saves
 * them.
 */
function devotionSelect(
  label: string,
  field: "devotion_variant1" | "devotion_variant2",
  { onSave, saved }: SavedOptions,
): JSX.Element {
  return (
    <label>
      {label}
      <select
        value={saved[field]}
        onChange={(event) => {
          onSave({ [field]: Number(event.currentTarget.value) });
        }}
      >
        {DEVOTION_MODIFIERS.map((name, index) => (
          <option key={name} value={index + FIRST_POSITION}>
            {name}
          </option>
        ))}
      </select>
    </label>
  );
}

/** `Socket Jewel`: whether an applied seed goes into its socket (`socketAllocate`). */
function socketJewelBox({ onSave, saved }: SavedOptions): JSX.Element {
  return (
    <label title="Applying a seed also equips the jewel in its jewel socket. The socket must be allocated on your current tree; if it isn't, the jewel is only added to your item list. A jewel already in that socket is replaced.">
      <input
        type="checkbox"
        checked={saved.socket_allocate}
        onChange={(event) => {
          onSave({ socket_allocate: event.currentTarget.checked });
        }}
      />
      Socket Jewel
    </label>
  );
}

function socketLabel(socket: TimelessSocketOption): string {
  const status = socket.allocated ? "allocated" : "unallocated";
  const counts = `${socket.allocated_notables_in_radius}/${socket.notables_in_radius} notables allocated`;
  return [socket.label, status, counts, socket.current_jewel].filter(Boolean).join(" · ");
}

/** The passives that the jewel type can protect: allocated notables in the radius, or of the
 * ascendancy for Reclaimed Malevolence. */
function protectable(
  catalog: TimelessFinderCatalog | undefined,
  options: FinderOptions,
): readonly TimelessNodeOption[] {
  if (!PROTECTING_TYPES.has(options.jewelType)) {
    return [];
  }
  if (options.jewelType === RECLAIMED_MALEVOLENCE) {
    return catalog?.ascendancy_notables ?? [];
  }
  const socket = catalog?.sockets.find((entry) => entry.node_id === options.socketId);
  return socket?.allocated_notables ?? [];
}

function TimelessFinderOptions({
  catalog,
  options,
  onChange,
  ...saved
}: {
  readonly catalog: TimelessFinderCatalog | undefined;
  readonly options: FinderOptions;
  readonly onChange: (patch: Partial<FinderOptions>) => void;
} & SavedOptions): JSX.Element {
  const jewel = catalog?.jewel_types.find((entry) => entry.id === options.jewelType);
  return (
    <>
      <div className="timeless-selects">
        <label>
          Jewel Type
          <select
            value={options.jewelType}
            onChange={(event) => {
              onChange({ jewelType: Number(event.currentTarget.value) });
            }}
          >
            {catalog?.jewel_types.map(({ id, name }) => (
              <option key={id} value={id}>
                {name}
              </option>
            ))}
          </select>
        </label>
        <label>
          Conqueror
          <select
            value={options.conqueror}
            onChange={(event) => {
              onChange({ conqueror: event.currentTarget.value });
            }}
          >
            {jewel?.conquerors.map(({ name, variant_text }) => (
              <option key={name} value={name}>
                {variant_text}
              </option>
            ))}
          </select>
        </label>
        <label>
          Jewel Socket
          <select
            value={options.socketId ?? ""}
            onChange={(event) => {
              onChange({ socketId: Number(event.currentTarget.value) });
            }}
          >
            {catalog?.sockets.map((socket) => (
              <option key={socket.node_id} value={socket.node_id}>
                {socketLabel(socket)}
              </option>
            ))}
          </select>
        </label>
      </div>
      <label>
        <input
          type="checkbox"
          checked={options.allocatedOnly}
          onChange={(event) => {
            onChange({ allocatedOnly: event.currentTarget.checked });
          }}
        />
        Only allocated nodes
      </label>
      {socketJewelBox(saved)}
      {options.allocatedOnly && (
        <TimelessNodeFilter
          protectable={protectable(catalog, options)}
          options={options}
          onChange={onChange}
        />
      )}
      {options.jewelType === MILITANT_FAITH && (
        <fieldset className="timeless-selects">
          <legend>Devotion modifiers</legend>
          {devotionSelect("First Devotion modifier", "devotion_variant1", saved)}
          {devotionSelect("Second Devotion modifier", "devotion_variant2", saved)}
        </fieldset>
      )}
    </>
  );
}

export { TimelessFinderOptions };
export type { FinderOptions };
