import type { JSX } from "react";
import type { NamedSetSummary } from "../../../backend/types";
import type { SetListActions } from "./use-set-list";
import { setTitle } from "./set-prompts";
import { useSetList } from "./use-set-list";

interface SetListProps extends SetListActions {
  readonly label: string;
  readonly sets: readonly NamedSetSummary[];
  readonly selected: number | undefined;
  readonly current?: number | undefined;
  readonly emptyText?: string | undefined;
  readonly rowTitle?: ((set: NamedSetSummary) => string) | undefined;
  readonly tooltip?: ((id: number) => string | undefined) | undefined;
}

const EMPTY_LIST = 0;
const FIRST_INDEX = 0;
const ACTIVE_TAB_INDEX = 0;
const INACTIVE_TAB_INDEX = -1;

function rowTabIndex(selected: number | undefined, id: number, index: number): number {
  if (selected !== undefined) {
    if (selected === id) {
      return ACTIVE_TAB_INDEX;
    }
    return INACTIVE_TAB_INDEX;
  }
  if (index === FIRST_INDEX) {
    return ACTIVE_TAB_INDEX;
  }
  return INACTIVE_TAB_INDEX;
}

function SetList(props: SetListProps): JSX.Element {
  const { bindList, ...events } = useSetList(props);
  return (
    <div
      ref={bindList}
      className="set-list"
      aria-label={props.label}
      role="listbox"
      tabIndex={INACTIVE_TAB_INDEX}
      onClick={events.handleClick}
      onDoubleClick={events.handleActivate}
      onKeyDown={events.handleKeyDown}
      onDragStart={events.handleDragStart}
      onDragOver={events.handleDragOver}
      onDrop={events.handleDrop}
    >
      <ul role="presentation">
        {props.sets.map((set, index) => (
          <li key={set.id} role="presentation">
            <button
              type="button"
              className="set-list-row"
              role="option"
              draggable
              tabIndex={rowTabIndex(props.selected, set.id, index)}
              aria-selected={props.selected === set.id}
              data-set-id={set.id}
              title={props.tooltip?.(set.id)}
            >
              {props.rowTitle?.(set) ?? setTitle(set.title)}
              {set.id === props.current && " (Current)"}
            </button>
          </li>
        ))}
      </ul>
      {props.sets.length === EMPTY_LIST && props.emptyText !== undefined && (
        <p>{props.emptyText}</p>
      )}
    </div>
  );
}

export { SetList };
