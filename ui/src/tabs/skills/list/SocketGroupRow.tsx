// One row of the Socket Groups list (`SkillListControl.lua:79-118, 241-267`).

import type { Game, SkillGroupView } from "../../../backend/types";
import type { JSX } from "react";
import { SlotIcon } from "../../../assets/ui-art/SlotIcon";
import type { SlotItemHint } from "../../../assets/ui-art/resolvers/slot-art";
import { formatSocketGroupRow } from "./group-row-format";
import { withKeys } from "../../../shared/with-keys";

interface SocketGroupRowProps {
  readonly group: SkillGroupView;
  readonly index: number;
  readonly game: Game;
  readonly evaluated: boolean;
  readonly isMain: boolean;
  readonly selected: boolean;
  readonly weaponSet: number;
  readonly slotItem: SlotItemHint | undefined;
}

const EMPTY = 0;

function rowLabelText(label: string, disabled: boolean): string {
  if (disabled) {
    return `${label} (Disabled)`;
  }
  return label;
}

function mutedClass(muted: boolean): string | undefined {
  if (muted) {
    return "socket-group-muted";
  }
  return undefined;
}

function SocketGroupRow({
  group,
  index,
  game,
  evaluated,
  isMain,
  selected,
  weaponSet,
  slotItem,
}: SocketGroupRowProps): JSX.Element {
  const row = formatSocketGroupRow({ evaluated, game, group, isMain, weaponSet });
  const tokens = withKeys(row.colors, (token) => `${token.color}:${token.char}`);
  return (
    <li role="presentation" className="socket-group-item">
      <button
        type="button"
        role="option"
        className="socket-group-row"
        draggable
        aria-selected={selected}
        data-group-index={index}
      >
        {group.slot !== null && <SlotIcon slot={group.slot} item={slotItem} />}
        <span className="socket-group-row-text">
          <span className={mutedClass(row.muted)}>{rowLabelText(row.label, row.disabled)}</span>
          {row.mainSuffix !== undefined && (
            <span className="socket-group-active">{` ${row.mainSuffix}`}</span>
          )}
          {row.fullDps && <span className="socket-group-fulldps"> (FullDPS)</span>}
          {tokens.length > EMPTY && (
            <span className="socket-group-colors">
              {" "}
              {tokens.map(({ item: token, key }: Readonly<(typeof tokens)[number]>, position) => (
                <span key={key}>
                  {position > EMPTY && "-"}
                  <span className={`gem-color-${token.color}`}>{token.char}</span>
                </span>
              ))}
            </span>
          )}
        </span>
      </button>
    </li>
  );
}

export { SocketGroupRow };
