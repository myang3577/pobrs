// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import "./config-list-select.css";
import type { ConfigChoice } from "../../../../backend/types/config";
import type { JSX } from "react";
import { useId } from "react";
import { useListSelect } from "./use-list-select";

const OPTION_TAB_INDEX = -1;

interface ConfigListSelectProps {
  /** The ID of the element that names the list. */
  readonly labelId: string;
  readonly choices: readonly ConfigChoice[];
  /** The index of the selected entry. */
  readonly selected: number;
  readonly disabled: boolean;
  readonly onSelect: (choice: ConfigChoice) => void;
  /** Receives the entry that the pointer points at, or `undefined` when the list closes. */
  readonly onPoint: ((choice: ConfigChoice | undefined) => void) | undefined;
}

function keepFocus(event: { readonly preventDefault: () => void }): void {
  event.preventDefault();
}

function choiceAt(choices: readonly ConfigChoice[], index?: number): ConfigChoice | undefined {
  if (index === undefined) {
    return undefined;
  }
  return choices[index];
}

/** The IDs of the open list and of its pointed entry, for the button. None while closed. */
function popupIds(
  id: string,
  pointed: number | undefined,
): { readonly popup?: string; readonly pointed?: string } {
  if (pointed === undefined) {
    return {};
  }
  return { pointed: `${id}-${String(pointed)}`, popup: id };
}

function entryTitle(choice: ConfigChoice, show: boolean): string | undefined {
  if (show && choice.tooltip !== null && choice.tooltip !== "") {
    return choice.tooltip;
  }
  return undefined;
}

/**
 * The drop-down list of a config option. Unlike a native select, it reports the entry under the
 * pointer, so that the tooltip of upstream can show the stat change of selecting it.
 */
function ConfigListSelect(props: ConfigListSelectProps): JSX.Element {
  const { choices, selected, labelId } = props;
  const id = useId();
  const state = useListSelect({
    count: choices.length,
    onPoint: (index) => {
      props.onPoint?.(choiceAt(choices, index));
    },
    onSelect: (index) => {
      const choice = choices[index];
      if (choice !== undefined) {
        props.onSelect(choice);
      }
    },
    selected,
  });
  const open = state.pointed !== undefined;
  const aria = popupIds(id, state.pointed);
  // Without a row tooltip that shows the pointed entry, the entries show their help as a title.
  const showTitles = props.onPoint === undefined;
  return (
    <div className="config-list-select" onBlur={state.handleBlur}>
      <button
        type="button"
        role="combobox"
        aria-labelledby={labelId}
        aria-expanded={open}
        aria-controls={aria.popup}
        aria-activedescendant={aria.pointed}
        className="config-list-button"
        disabled={props.disabled}
        onClick={state.handleClick}
        onKeyDown={state.handleKey}
      >
        {choices[selected]?.label}
      </button>
      {open && (
        <div
          id={id}
          className="config-list-options"
          role="listbox"
          tabIndex={OPTION_TAB_INDEX}
          aria-labelledby={labelId}
          onMouseOver={state.handleHoverOption}
          onFocus={state.handleHoverOption}
          onKeyDown={state.handleKey}
          onMouseDown={keepFocus}
          onClick={state.handlePickOption}
        >
          {choices.map((choice, index) => (
            <button
              key={String(choice.value)}
              type="button"
              id={`${id}-${String(index)}`}
              role="option"
              aria-selected={index === selected}
              className="config-list-option"
              data-pointed={index === state.pointed}
              data-choice-index={index}
              tabIndex={OPTION_TAB_INDEX}
              title={entryTitle(choice, showTitles)}
            >
              {choice.label}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

export { ConfigListSelect };
