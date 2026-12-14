import type { JSX, ReactNode } from "react";
import { useCallback, useMemo, useState } from "react";
import { BuildSetSelector } from "./BuildSetSelector";
import { ItemSetManager } from "./shared/ItemSetManager";
import type { ItemSetManagerOptions } from "./shared/ItemSetManager";
import type { SetEdits } from "./set-edits";
import { SetManager } from "./manager/SetManager";
import type { SetManagerOptions } from "./manager/use-set-manager";
import { setOperations } from "./set-edits";

type BuildSetControlsProps = Pick<SetManagerOptions, "active" | "kind" | "onSelect" | "sets"> & {
  readonly label: string;
  readonly shared?: ItemSetManagerOptions | undefined;
  readonly edits: SetEdits;
  readonly renderTooltip?: ((id: number) => ReactNode) | undefined;
};

const SINGLE_SET = 1;
const EMPTY_LIST = 0;

function BuildSetControls({
  active,
  edits,
  kind,
  label,
  onSelect,
  sets,
  shared,
  renderTooltip,
}: BuildSetControlsProps): JSX.Element | undefined {
  const [open, setOpen] = useState(false);
  const openManager = useCallback(() => {
    setOpen(true);
  }, []);
  const closeManager = useCallback(() => {
    setOpen(false);
  }, []);
  const options = useMemo(
    () => ({
      active,
      handleClose: closeManager,
      kind,
      onSelect,
      operations: setOperations(edits),
      sets,
    }),
    [active, closeManager, edits, kind, onSelect, sets],
  );

  if (sets.length === EMPTY_LIST) {
    return undefined;
  }

  return (
    <>
      <BuildSetSelector
        disabled={kind !== "config_set" && sets.length <= SINGLE_SET}
        renderTooltip={renderTooltip}
        active={active}
        label={label}
        sets={sets}
        onSelect={onSelect}
        onManage={openManager}
      />
      {open && shared === undefined && <SetManager manager={options} />}
      {open && shared !== undefined && <ItemSetManager manager={options} shared={shared} />}
    </>
  );
}

export { BuildSetControls };
