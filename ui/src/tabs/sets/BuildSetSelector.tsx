import type { JSX, ReactNode } from "react";
import type { NamedSetSummary } from "../../backend/types";
import { SetDropdown } from "./SetDropdown";
import { SetSelector } from "./SetSelector";
import { setTitle } from "./manager/set-prompts";
import { useCallback } from "react";

interface BuildSetSelectorProps {
  readonly label: string;
  readonly active: number;
  readonly sets: readonly NamedSetSummary[];
  readonly onSelect: (id: number) => Promise<boolean>;
  readonly onManage: () => void;
  readonly disabled?: boolean | undefined;
  readonly renderTooltip?: ((id: number) => ReactNode) | undefined;
}

function BuildSetSelector({
  active,
  disabled,
  label,
  onManage,
  onSelect,
  sets,
  renderTooltip,
}: BuildSetSelectorProps): JSX.Element {
  const select = useCallback(
    (event: { readonly currentTarget: { readonly value: string } }) => {
      void onSelect(Number(event.currentTarget.value));
    },
    [onSelect],
  );

  return (
    <SetSelector label={label}>
      {renderTooltip === undefined && (
        <select aria-label={label} value={active} disabled={disabled} onChange={select}>
          {sets.map((set) => (
            <option key={set.id} value={set.id}>
              {setTitle(set.title)}
            </option>
          ))}
        </select>
      )}
      {renderTooltip !== undefined && (
        <SetDropdown
          active={active}
          closedTooltip={false}
          disabled={disabled}
          label={label}
          onManageSpecs={undefined}
          onSelect={onSelect}
          sets={sets}
          renderTooltip={renderTooltip}
        />
      )}
      <button type="button" onClick={onManage}>
        Manage...
      </button>
    </SetSelector>
  );
}

export { BuildSetSelector };
