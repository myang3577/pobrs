import "./specs.css";
import type { JSX } from "react";
import type { LoadSpecTooltip } from "./use-spec-tooltip";
import { SetSelector } from "../../../tabs/sets/SetSelector";
import type { SpecSelection } from "./use-spec-select";
import { SpecTooltip } from "./SpecTooltip";
import { specListText } from "./spec-row";
import { useId } from "react";
import { useSpecSelect } from "./use-spec-select";
import { useSpecTooltip } from "./use-spec-tooltip";

const MANAGE_LABEL = "Manage trees... (ctrl-m)";
const OPTION_TAB_INDEX = -1;

interface SpecSelectProps extends SpecSelection {
  readonly loadSpecTooltip: LoadSpecTooltip | undefined;
  readonly revision: string;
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
        className="spec-option"
        data-pointed={index === list.pointed}
        data-spec-index={index}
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

function SpecSelect(props: SpecSelectProps): JSX.Element {
  const { bindAnchor, ...state } = useSpecSelect(props);
  const tooltip = useSpecTooltip(props.loadSpecTooltip, state.tooltipSpec, props.revision);
  const id = useId();
  const list = { active: state.activeIndex, id, pointed: state.pointed };
  const popupId = openId(state.open, id);
  const activeSpec = props.sets[state.activeIndex];
  return (
    <SetSelector label="">
      <div
        ref={bindAnchor}
        className="spec-select-anchor"
        onBlur={state.handleBlur}
        onMouseLeave={state.handleLeave}
      >
        <button
          type="button"
          role="combobox"
          aria-label="Tree Spec"
          aria-expanded={state.open}
          aria-controls={popupId}
          aria-activedescendant={openId(state.open, `${id}-${state.pointed}`)}
          className="spec-select-button"
          onMouseEnter={state.handleHoverCurrent}
          onClick={state.handleClick}
          onKeyDown={state.handleKey}
        >
          {activeSpec !== undefined && specListText(activeSpec)}
        </button>
        {state.open && (
          <div className="spec-dropdown">
            <div
              id={id}
              className="spec-options"
              role="listbox"
              tabIndex={OPTION_TAB_INDEX}
              aria-label="Tree Spec"
              onMouseOver={state.handleHoverOption}
              onFocus={state.handleHoverOption}
              onKeyDown={state.handleKey}
              onMouseDown={keepFocus}
              onClick={state.handlePickOption}
            >
              <ul role="presentation">
                {props.sets.map((set, index) => renderOption(specListText(set), index, list))}
                {props.onManageSpecs !== undefined &&
                  renderOption(MANAGE_LABEL, props.sets.length, list)}
              </ul>
            </div>
            {tooltip !== undefined && (
              <div className="spec-select-tooltip" data-open="true" role="tooltip">
                <SpecTooltip tooltip={tooltip} />
              </div>
            )}
          </div>
        )}
        {!state.open && tooltip !== undefined && (
          <div className="spec-select-tooltip" data-open="false" role="tooltip">
            <SpecTooltip tooltip={tooltip} />
          </div>
        )}
      </div>
    </SetSelector>
  );
}

export { MANAGE_LABEL, SpecSelect };
