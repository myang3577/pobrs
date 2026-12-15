import "./set-dropdown.css";
import type { JSX, ReactNode } from "react";
import type { SetSelection } from "./use-set-dropdown";
import { setTitle } from "./manager/set-prompts";
import { useId } from "react";
import { useSetDropdown } from "./use-set-dropdown";

const OPTION_TAB_INDEX = -1;

interface SetDropdownProps extends SetSelection {
  readonly label: string;
  readonly disabled?: boolean | undefined;
  readonly manageLabel?: string | undefined;
  readonly renderTooltip?: ((id: number) => ReactNode) | undefined;
  /**
   * Whether the tooltip of the active set also shows on hover while the list is closed, as
   * upstream's tree spec drop-down. The item set drop-down shows it only for the entries of the
   * open list.
   */
  readonly closedTooltip: boolean;
}

function renderOption(
  title: string,
  index: number,
  list: { readonly id: string; readonly pointed: number; readonly active: number },
): JSX.Element {
  return (
    <li key={index} role="presentation">
      <button
        type="button"
        id={`${list.id}-${index}`}
        role="option"
        aria-selected={index === list.active}
        className="set-option"
        data-pointed={index === list.pointed}
        data-set-index={index}
        tabIndex={OPTION_TAB_INDEX}
      >
        {title}
      </button>
    </li>
  );
}

function keepFocus(event: { readonly preventDefault: () => void }): void {
  event.preventDefault();
}

function openId(open: boolean, id: string): string | undefined {
  if (open) {
    return id;
  }
  return undefined;
}

/** The tree bar sits at the bottom of the tree, so a list with a Manage entry opens upward. */
function placementOf(manageLabel: string | undefined): "above" | "below" {
  if (manageLabel === undefined) {
    return "below";
  }
  return "above";
}

/** Upstream's `DropDownControl` draws no tooltip while it is disabled. */
function tooltipOf(
  props: SetDropdownProps,
  { open, tooltipSet }: { readonly open: boolean; readonly tooltipSet: number | undefined },
): ReactNode {
  if (tooltipSet === undefined || props.disabled === true || (!open && !props.closedTooltip)) {
    return undefined;
  }
  return props.renderTooltip?.(tooltipSet);
}

/**
 * A set drop-down like upstream's `DropDownControl` with a tooltip for the hovered set. The list
 * can end with a Manage entry.
 */
function SetDropdown(props: SetDropdownProps): JSX.Element {
  const { bindAnchor, ...state } = useSetDropdown(props);
  const tooltip = tooltipOf(props, state);
  const id = useId();
  const list = { active: state.activeIndex, id, pointed: state.pointed };
  const popupId = openId(state.open, id);
  return (
    <div
      ref={bindAnchor}
      className="set-dropdown-anchor"
      data-placement={placementOf(props.manageLabel)}
      onBlur={state.handleBlur}
      onMouseLeave={state.handleLeave}
    >
      <button
        type="button"
        role="combobox"
        aria-label={props.label}
        aria-expanded={state.open}
        aria-controls={popupId}
        aria-activedescendant={openId(state.open, `${id}-${state.pointed}`)}
        className="set-dropdown-button"
        disabled={props.disabled}
        onMouseEnter={state.handleHoverCurrent}
        onClick={state.handleClick}
        onKeyDown={state.handleKey}
      >
        {setTitle(props.sets[state.activeIndex]?.title ?? "")}
      </button>
      {state.open && (
        <div className="set-dropdown">
          <div
            id={id}
            className="set-options"
            role="listbox"
            tabIndex={OPTION_TAB_INDEX}
            aria-label={props.label}
            onMouseOver={state.handleHoverOption}
            onFocus={state.handleHoverOption}
            onKeyDown={state.handleKey}
            onMouseDown={keepFocus}
            onClick={state.handlePickOption}
          >
            <ul role="presentation">
              {props.sets.map((set, index) => renderOption(setTitle(set.title), index, list))}
              {props.manageLabel !== undefined &&
                renderOption(props.manageLabel, props.sets.length, list)}
            </ul>
          </div>
          {tooltip !== undefined && (
            <div className="set-dropdown-tooltip" data-open="true" role="tooltip">
              {tooltip}
            </div>
          )}
        </div>
      )}
      {!state.open && tooltip !== undefined && (
        <div className="set-dropdown-tooltip" data-open="false" role="tooltip">
          {tooltip}
        </div>
      )}
    </div>
  );
}

export { SetDropdown };
