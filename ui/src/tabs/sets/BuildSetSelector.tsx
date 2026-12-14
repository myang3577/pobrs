import type { JSX } from "react";
import type { NamedSetSummary } from "../../backend/types";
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
}

function BuildSetSelector({
  active,
  disabled,
  label,
  onManage,
  onSelect,
  sets,
}: BuildSetSelectorProps): JSX.Element {
  const select = useCallback(
    (event: { readonly currentTarget: { readonly value: string } }) => {
      void onSelect(Number(event.currentTarget.value));
    },
    [onSelect],
  );

  return (
    <SetSelector label={label}>
      <select aria-label={label} value={active} disabled={disabled} onChange={select}>
        {sets.map((set) => (
          <option key={set.id} value={set.id}>
            {setTitle(set.title)}
          </option>
        ))}
      </select>
      <button type="button" onClick={onManage}>
        Manage...
      </button>
    </SetSelector>
  );
}

export { BuildSetSelector };
