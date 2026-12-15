// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import "./gem-select.css";
import type { GemOption, GemView } from "../../../backend/types";
import type { JSX, MouseEvent } from "react";
import { useId, useRef, useState } from "react";
import { AnchoredLayer } from "../../../shared/anchored-layer/AnchoredLayer";
import { ClosedTooltip } from "./ClosedTooltip";
import { GemChoiceTooltip } from "./list/GemChoiceTooltip";
import { GemKindButtons } from "./GemKindButtons";
import { GemSelectDropdown } from "./list/GemSelectDropdown";
import type { GemSelectInput } from "./use-gem-select";
import { gemColorClass } from "../../../assets/ui-art/gem-tooltip/gem-color";
import { optionId } from "./list/option-id";
import { useGemSelect } from "./use-gem-select";

const NONE = -1;

interface GemSelectProps extends GemSelectInput {
  /** The accessible name of the box. */
  readonly label: string;
  /** An item or a passive grants the gem, so it cannot change. */
  readonly disabled: boolean;
  /** Whether the New button of the socket group list focuses this box. */
  readonly newGroupFocus: boolean;
  /** The pointer or the focus comes to the box, for the support highlight. */
  readonly onHover: () => void;
  readonly onHoverEnd: () => void;
  /** Shift + right-click: the build planner note of the gem (`PoE` 2). */
  readonly onNote: (() => void) | undefined;
}

/** The box shows the name of the gem of the slot in the gem color. */
function inputClass(open: boolean, gem: GemView | undefined): string {
  if (open || gem === undefined) {
    return "gem-select-input";
  }
  return `gem-select-input ${gemColorClass(gem.color)}`;
}

function wrapperClass(open: boolean): string {
  if (open) {
    return "gem-select open";
  }
  return "gem-select";
}

/** The gem of the tooltip of the open list: the gem under the pointer, else the selected gem. */
function tooltipGem(
  list: readonly GemOption[],
  hovered: number | undefined,
  selected: number,
): GemOption | undefined {
  return list[hovered ?? selected];
}

function activeOption(listId: string, selected: number): string | undefined {
  if (selected === NONE) {
    return undefined;
  }
  return optionId(listId, selected);
}

/**
 * The gem combobox of a gem slot (`GemSelectControl`): a search box that lists every gem, with the
 * supports of the group first by their stat change. The slot after the last gem adds a gem; the
 * other slots replace their gem.
 */
function GemSelect(props: GemSelectProps): JSX.Element {
  const { disabled, gem, gemIndex, groupIndex } = props;
  const inputRef = useRef<HTMLInputElement>(null);
  const boxRef = useRef<HTMLDivElement>(null);
  const state = useGemSelect(props, inputRef);
  const listId = useId();
  const [hovered, setHovered] = useState(false);
  const { list, selected, view } = state;
  const shownGem = tooltipGem(list.list, view.hovered, selected);
  function handleContextMenu(event: MouseEvent): void {
    event.preventDefault();
    if (event.shiftKey && props.onNote !== undefined) {
      props.onNote();
    } else if (!disabled) {
      state.handleActivate();
    }
  }
  return (
    <div
      ref={boxRef}
      className={wrapperClass(view.open)}
      onMouseEnter={() => {
        setHovered(true);
        props.onHover();
      }}
      onMouseLeave={() => {
        setHovered(false);
        props.onHoverEnd();
      }}
    >
      <input
        ref={inputRef}
        type="text"
        role="combobox"
        aria-label={props.label}
        aria-expanded={view.open}
        aria-controls={listId}
        aria-autocomplete="list"
        aria-activedescendant={activeOption(listId, selected)}
        data-gem-name-input={props.newGroupFocus || undefined}
        className={inputClass(view.open, gem)}
        value={state.text}
        disabled={disabled}
        spellCheck={false}
        onFocus={() => {
          state.handleOpen();
          props.onHover();
        }}
        onBlur={() => {
          state.handleClose();
          props.onHoverEnd();
        }}
        onMouseDown={state.handleAllKinds}
        onChange={(event) => {
          state.handleSearch(event.target.value);
        }}
        onKeyDown={state.handleKeyDown}
        onContextMenu={handleContextMenu}
      />
      {view.open && list.sorting && <span className="gem-select-sorting">Sorting</span>}
      {!disabled && !view.open && <GemKindButtons onKind={state.handleKind} />}
      {view.open && (
        <>
          <AnchoredLayer anchorRef={boxRef} className="gem-select-drop">
            <GemSelectDropdown
              id={listId}
              label={`${props.label} gems`}
              list={list.list}
              query={view.query}
              sort={list.sort}
              selected={selected}
              onHover={state.handleHover}
              onLeave={state.handleLeave}
              onPick={state.handlePick}
              onKeyDown={state.handleKeyDown}
            />
          </AnchoredLayer>
          {shownGem !== undefined && (
            <AnchoredLayer anchorRef={boxRef} placement="beside" className="gem-select-tip">
              <GemChoiceTooltip
                gem={shownGem}
                groupIndex={groupIndex}
                gemIndex={gemIndex}
                quality={props.ranker.visibility.options.default_gem_quality}
              />
            </AnchoredLayer>
          )}
        </>
      )}
      {hovered && !view.open && (
        <AnchoredLayer anchorRef={boxRef} placement="beside" className="gem-select-tip">
          <ClosedTooltip gem={gem} groupIndex={groupIndex} gemIndex={gemIndex} />
        </AnchoredLayer>
      )}
    </div>
  );
}

export { GemSelect };
