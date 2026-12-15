import type { JSX, ReactNode } from "react";
import { useCallback, useMemo, useState } from "react";
import { BuildSetSelector } from "./BuildSetSelector";
import { ItemSetManager } from "./shared/ItemSetManager";
import type { ItemSetManagerOptions } from "./shared/ItemSetManager";
import type { ItemSetSummary } from "../../backend/types";
import type { SetEdits } from "./set-edits";
import { SetManager } from "./manager/SetManager";
import type { SetManagerOptions } from "./manager/use-set-manager";
import { setOperations } from "./set-edits";

type BuildSetControlsProps =
  | (Pick<SetManagerOptions, "active" | "onSelect" | "sets"> & {
      readonly kind: "config_set" | "skill_set";
      readonly label: string;
      readonly edits: SetEdits;
      readonly shared?: undefined;
      readonly renderTooltip?: ((id: number) => ReactNode) | undefined;
    })
  | (Pick<SetManagerOptions, "active" | "onSelect"> & {
      readonly kind: "item_set";
      readonly sets: readonly ItemSetSummary[];
      readonly label: string;
      readonly edits: SetEdits;
      readonly shared: ItemSetManagerOptions;
      readonly renderTooltip?: ((id: number) => ReactNode) | undefined;
    });

const SINGLE_SET = 1;
const EMPTY_LIST = 0;

type ItemManagerOptions = Omit<SetManagerOptions, "sets"> & {
  readonly sets: readonly ItemSetSummary[];
};

function itemManagerOptions(
  props: BuildSetControlsProps,
  base: Pick<SetManagerOptions, "active" | "handleClose" | "onSelect" | "operations">,
): ItemManagerOptions | undefined {
  if (props.shared !== undefined) {
    return { ...base, kind: props.kind, sets: props.sets };
  }
  return undefined;
}

function BuildSetControls(props: BuildSetControlsProps): JSX.Element | undefined {
  const { active, edits, kind, label, onSelect, renderTooltip, sets } = props;
  const [open, setOpen] = useState(false);
  const openManager = useCallback(() => {
    setOpen(true);
  }, []);
  const closeManager = useCallback(() => {
    setOpen(false);
  }, []);
  const operations = useMemo(() => setOperations(edits), [edits]);
  const options = useMemo(
    () => ({ active, handleClose: closeManager, kind, onSelect, operations, sets }),
    [active, closeManager, kind, onSelect, operations, sets],
  );
  const itemOptions = useMemo(
    () => itemManagerOptions(props, { active, handleClose: closeManager, onSelect, operations }),
    [active, closeManager, onSelect, operations, props],
  );

  if (sets.length === EMPTY_LIST) {
    return undefined;
  }

  return (
    <>
      <BuildSetSelector
        disabled={sets.length <= SINGLE_SET}
        renderTooltip={renderTooltip}
        active={active}
        label={label}
        sets={sets}
        onSelect={onSelect}
        onManage={openManager}
      />
      {open && itemOptions === undefined && <SetManager manager={options} />}
      {open && props.shared !== undefined && itemOptions !== undefined && (
        <ItemSetManager manager={itemOptions} shared={props.shared} />
      )}
    </>
  );
}

export { BuildSetControls };
