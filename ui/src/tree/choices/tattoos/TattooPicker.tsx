// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Tauri `Option<String>` arguments use JSON null.
/* oxlint-disable unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { TattooView, TreeNodeView } from "../../../backend/types";
import type { JSX } from "react";
import { Modal } from "../../../header/modals/Modal";
import type { TattooChoices } from "./use-tattoo-choice";
import { tattooCountTooltip } from "./tattoo-count";
import { useState } from "react";
import { withKeys } from "../../../shared/with-keys";

/** The tattoos that a character can have. Upstream shows a higher count in red. */
const MAX_TATTOOS = 50;

interface TattooPickerProps {
  readonly node: TreeNodeView;
  /** The tattoos that the node accepts. */
  readonly tattoos: readonly TattooView[];
  readonly choices: TattooChoices;
  /** The tattoo that the popup selects first: the last one added to a node like this one. */
  readonly initial: string | undefined;
  readonly showLegacy: boolean;
  readonly onShowLegacy: (show: boolean) => void;
  /** Remembers the tattoo of the node for the next popup. */
  readonly onRemember: (node: TreeNodeView, tattoo: string) => void;
  /** Forgets the tattoo of the node. */
  readonly onForget: (node: TreeNodeView) => void;
  readonly onClose: () => void;
}

function countClass(used: number): string | undefined {
  if (used > MAX_TATTOOS) {
    return "diff-neg";
  }
  return undefined;
}

/** The tattoos of the list, sorted by name. Legacy tattoos only show on request. */
function listed(tattoos: readonly TattooView[], showLegacy: boolean): readonly TattooView[] {
  return tattoos
    .filter((tattoo) => showLegacy || !tattoo.legacy)
    .toSorted((first, second) => first.name.localeCompare(second.name));
}

/**
 * The `Replace Modifier of Node` popup of upstream `TreeTab:ModifyNodePopup`: the `Modifier:`
 * drop-down with the stats of the chosen tattoo, Add, Reset Node, Cancel, `Tattoo Count` and
 * `Show Legacy Tattoos:`.
 */
function TattooPicker(props: TattooPickerProps): JSX.Element {
  const { node, choices, showLegacy, onClose, onRemember } = props;
  const shown = listed(props.tattoos, showLegacy);
  const [picked, setPicked] = useState(props.initial);
  const [first] = shown;
  const selected = shown.find((tattoo) => tattoo.name === picked) ?? first;
  const used = choices.applied.length;
  return (
    <Modal title="Replace Modifier of Node" onClose={onClose} closeButton={false}>
      <label>
        Modifier:
        <select
          value={selected?.name ?? ""}
          onChange={(event) => {
            setPicked(event.currentTarget.value);
          }}
        >
          {shown.map((tattoo) => (
            <option key={tattoo.name} value={tattoo.name} title={tattoo.stats.join("\n")}>
              {tattoo.name}
            </option>
          ))}
        </select>
      </label>
      <div>
        {withKeys(selected?.stats ?? [], (line) => line).map(({ item, key }) => (
          <div key={key}>{item}</div>
        ))}
      </div>
      <div className="modal-actions">
        <button
          type="button"
          disabled={selected === undefined}
          onClick={() => {
            if (selected !== undefined) {
              choices.onSetTattoo(node.id, selected.name);
              onRemember(node, selected.name);
            }
            onClose();
          }}
        >
          Add
        </button>
        <button
          type="button"
          onClick={() => {
            if (node.replaced === true) {
              choices.onSetTattoo(node.id, null);
            }
            props.onForget(node);
            onClose();
          }}
        >
          Reset Node
        </button>
        <button type="button" onClick={onClose}>
          Cancel
        </button>
      </div>
      <div className="modal-actions">
        <button type="button" title={tattooCountTooltip(choices.applied)}>
          Tattoo Count: <span className={countClass(used)}>{used}</span>/{MAX_TATTOOS}
        </button>
        <label className="check">
          Show Legacy Tattoos:
          <input
            type="checkbox"
            checked={showLegacy}
            onChange={(event) => {
              props.onShowLegacy(event.currentTarget.checked);
            }}
          />
        </label>
      </div>
    </Modal>
  );
}

export { TattooPicker };
