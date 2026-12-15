// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props carry readonly base item lists.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import "./craft-item.css";
import type { BaseItemOption, Game } from "../../../../backend/types";
import type { JSX, ReactNode } from "react";
import {
  RARITIES,
  RARITY_LABELS,
  baseTypesOf,
  basesOfType,
  craftedItemText,
  hasTitle,
  isRarity,
  needsTextEdit,
} from "./craft-item";
import { useId, useState } from "react";
import type { CraftChoice } from "./craft-item";
import type { GameList } from "../../../use-game-list";
import { Modal } from "../../../../header/modals/Modal";

const FIRST = 0;
const NONE = 0;

interface CraftItemDialogProps {
  readonly game: Game;
  readonly bases: GameList<BaseItemOption>;
  readonly choice: CraftChoice;
  readonly onChoiceChange: (choice: CraftChoice) => void;
  /** Called with the text of the new item and whether its text needs an edit. */
  readonly onCreate: (rawText: string, editText: boolean) => void;
  readonly onClose: () => void;
}

/** The chosen entry of `options`, or the first one when the choice is not in them. */
function chosen(options: readonly string[], value: string): string {
  if (options.includes(value)) {
    return value;
  }
  return options.at(FIRST) ?? "";
}

/** The `<option>` elements of `values`, with their labels. */
function optionsOf(values: readonly string[], label = (value: string): string => value): ReactNode {
  return values.map((value) => (
    <option key={value} value={value}>
      {label(value)}
    </option>
  ));
}

/** The label of a rarity value. */
function rarityLabel(value: string): string {
  if (isRarity(value)) {
    return RARITY_LABELS[value];
  }
  return value;
}

/** The draft of the dialog: the chosen rarity, name, type, and base, and the bases of the type. */
function useCraftDraft(
  bases: readonly BaseItemOption[],
  choice: CraftChoice,
): {
  readonly draft: CraftChoice;
  readonly types: readonly string[];
  readonly typeBases: readonly BaseItemOption[];
  readonly base: BaseItemOption | undefined;
  readonly update: (next: Partial<CraftChoice>) => void;
} {
  const [state, setState] = useState(choice);
  const types = baseTypesOf(bases);
  const type = chosen(types, state.type);
  const typeBases = basesOfType(bases, type);
  const baseLabel = chosen(
    typeBases.map((entry) => entry.label),
    state.base,
  );
  return {
    base: typeBases.find((entry) => entry.label === baseLabel),
    draft: { ...state, base: baseLabel, type },
    typeBases,
    types,
    update: (next) => {
      setState({ ...state, ...next });
    },
  };
}

/**
 * The "Craft Item" dialog of upstream `ItemsTab`: Rarity (with Name for rare and unique items),
 * Type, and Base, then Create or Cancel. Create shows the new item as the display item.
 */
function CraftItemDialog({
  game,
  bases,
  choice,
  onChoiceChange,
  onCreate,
  onClose,
}: CraftItemDialogProps): JSX.Element {
  const { base, draft, typeBases, types, update } = useCraftDraft(bases.items, choice);
  const rarityId = useId();
  const typeId = useId();
  const baseId = useId();
  function create(chosenBase: BaseItemOption): void {
    onChoiceChange({ ...draft, name: "" });
    onCreate(
      craftedItemText(game, chosenBase, draft),
      needsTextEdit(game, chosenBase, draft.rarity),
    );
  }
  return (
    <Modal title="Craft Item" className="craft-item-modal" onClose={onClose} closeButton={false}>
      <div className="craft-item-dialog">
        <div className="craft-item-fields">
          <label htmlFor={rarityId}>Rarity:</label>
          <div className="craft-rarity-row">
            <select
              id={rarityId}
              value={draft.rarity}
              onChange={(event) => {
                const { value } = event.target;
                if (isRarity(value)) {
                  update({ rarity: value });
                }
              }}
            >
              {optionsOf(RARITIES, rarityLabel)}
            </select>
            {hasTitle(draft.rarity) && (
              <input
                type="text"
                aria-label="Name"
                placeholder="Name"
                value={draft.name}
                onChange={(event) => {
                  update({ name: event.target.value });
                }}
              />
            )}
          </div>
          <label htmlFor={typeId}>Type:</label>
          <select
            id={typeId}
            value={draft.type}
            disabled={types.length === NONE}
            onChange={(event) => {
              update({ base: "", type: event.target.value });
            }}
          >
            {optionsOf(types)}
          </select>
          <label htmlFor={baseId}>Base:</label>
          <select
            id={baseId}
            value={draft.base}
            disabled={base === undefined}
            onChange={(event) => {
              update({ base: event.target.value });
            }}
          >
            {optionsOf(typeBases.map((entry) => entry.label))}
          </select>
        </div>
        {bases.error !== undefined && (
          <p className="error" role="alert">
            {bases.error}
          </p>
        )}
        <div className="modal-actions">
          <button
            type="button"
            disabled={base === undefined}
            onClick={() => {
              if (base !== undefined) {
                create(base);
              }
            }}
          >
            Create
          </button>
          <button type="button" onClick={onClose}>
            Cancel
          </button>
        </div>
      </div>
    </Modal>
  );
}

export { CraftItemDialog };
